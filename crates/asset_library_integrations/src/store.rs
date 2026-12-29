//! Which projects are connected, what was imported into them, and what changed since.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use asset_library_core::assets::{self, join};
use asset_library_core::copies::hash;
use asset_library_core::formats::{Format, FORMATS};
use asset_library_core::{collections, export, locate, milliseconds, now, settings, Error, Result};
use rusqlite::{params, Connection as Db, OptionalExtension};
use serde::Serialize;

use crate::convert::opens;
use crate::plan::Plan;
use crate::{all, by_id, BLENDER, Installation, Item, Options, Program};

/// A project of a program that belongs to a project in the app.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Connection {
    pub id: i64,
    pub collection_id: i64,
    pub program: String,
    pub program_name: &'static str,
    /// What is left to do there after an import.
    pub after: Option<&'static str>,
    pub path: PathBuf,
    pub name: String,
    /// Those of the last import.
    pub options: Options,
    /// Its folder can be reached.
    pub there: bool,
}

pub fn connections(db: &Db) -> Result<Vec<Connection>> {
    let mut find = db.prepare_cached(
        "SELECT id, collection_id, program, path, name, options FROM connections ORDER BY name COLLATE NOCASE, id",
    )?;
    let rows = find.query_map([], |row| {
        let (program, path, options): (String, String, String) = (row.get(2)?, row.get(3)?, row.get(5)?);
        Ok(Connection {
            id: row.get(0)?,
            collection_id: row.get(1)?,
            program_name: by_id(&program).map_or("", |program| program.about().name),
            after: by_id(&program).ok().and_then(|program| program.about().after),
            program,
            there: Path::new(&path).is_dir(),
            path: path.into(),
            name: row.get(4)?,
            // Settings that a newer version wrote are no reason to lose the project.
            options: serde_json::from_str(&options).unwrap_or_default(),
        })
    })?;
    let all = rows.collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(all.into_iter().filter(|one| !one.program_name.is_empty()).collect())
}

pub fn connection(db: &Db, id: i64) -> Result<Connection> {
    let found = connections(db)?.into_iter().find(|one| one.id == id);
    found.ok_or_else(|| Error::NotFound("This project is not connected any more.".into()))
}

/// Connects a project to one in the app, or to a new one with the same name.
pub fn connect(db: &Db, program: &str, path: &Path, collection: Option<i64>) -> Result<i64> {
    let found = by_id(program)?.project(path)?;
    let path = found.path.to_string_lossy();
    let path = path.trim_end_matches(['/', '\\']);
    let all = connections(db)?;
    if let Some(known) = all.iter().find(|one| one.program == program && is_same(&one.path, Path::new(path))) {
        return Err(Error::Invalid(format!("{} is connected already.", known.name)));
    }
    let collection = match collection {
        Some(id) => id,
        None => {
            let known = collections::all(db)?;
            let taken = |name: &str| known.iter().any(|one| one.is_project && one.name.eq_ignore_ascii_case(name));
            collections::create(db, &export::free_name(&found.name, taken), None, true)?
        }
    };
    db.execute(
        "INSERT INTO connections (collection_id, program, path, name, added_at) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![collection, program, path, found.name, now()],
    )?;
    Ok(db.last_insert_rowid())
}

/// Folders can be written with both kinds of slashes.
pub fn is_same(one: &Path, other: &Path) -> bool {
    let tidy = |path: &Path| path.to_string_lossy().replace('\\', "/").trim_end_matches('/').to_lowercase();
    tidy(one) == tidy(other)
}

/// Forgets a project and what was imported. No file in it is touched.
pub fn disconnect(db: &Db, id: i64) -> Result<()> {
    db.execute("DELETE FROM connections WHERE id = ?1", [id])?;
    Ok(())
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Recent {
    pub path: PathBuf,
    pub name: String,
    pub connected: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Known {
    #[serde(flatten)]
    pub about: &'static crate::About,
    pub installations: Vec<Installation>,
    /// The formats that it can show, see [`Program::shows`].
    pub shows: Vec<&'static str>,
    /// The one that the user picked, or else the newest.
    pub chosen: Option<Installation>,
    pub by_hand: bool,
}

fn choice_key(program: &str) -> String {
    format!("program.{program}")
}

/// The program itself, to start it.
pub fn chosen(db: &Db, program: &dyn Program) -> Result<Option<PathBuf>> {
    let own = settings::get(db, &choice_key(program.about().id))?.map(PathBuf::from).filter(|path| path.is_file());
    Ok(own.or_else(|| program.installations().into_iter().next().map(|one| one.path)))
}

/// Says which installation to use, or with `None` the newest one that is found.
pub fn choose(db: &Db, program: &str, path: Option<&Path>) -> Result<()> {
    let program = by_id(program)?.about().id;
    if let Some(path) = path.filter(|path| !path.is_file()) {
        return Err(Error::NotFound(format!("{} is not there.", path.display())));
    }
    settings::set(db, &choice_key(program), &path.map(|path| path.to_string_lossy()).unwrap_or_default())
}

/// Whether a program can open a file, by itself or after Blender converted it.
fn is_shown(program: &dyn Program, format: &Format, blender: bool) -> bool {
    program.shows(format) || (blender && program.bridge().is_some() && opens(format))
}

pub fn programs(db: &Db) -> Result<Vec<Known>> {
    let blender = chosen(db, by_id(BLENDER)?)?.is_some();
    all()
        .iter()
        .map(|program| {
            let about = program.about();
            let installations = program.installations();
            let chosen = chosen(db, *program)?.and_then(|path| Installation::of(&path, about.tested));
            let by_hand = chosen.is_some() && chosen != installations.first().cloned();
            let shows = FORMATS.iter().filter(|format| is_shown(*program, format, blender)).map(|format| format.id).collect();
            Ok(Known { about, installations, shows, chosen, by_hand })
        })
        .collect()
}

/// Projects that a program was used with lately, those that are still there.
pub fn recent(connected: &[Connection], program: &str) -> Result<Vec<Recent>> {
    /// Nobody looks further down.
    const MOST: usize = 30;
    let program = by_id(program)?;
    let projects = program.recent().into_iter().filter_map(|path| program.project(&path).ok()).take(MOST);
    let is_connected = |path: &Path| {
        connected.iter().any(|one| one.program == program.about().id && is_same(&one.path, path))
    };
    Ok(projects.map(|found| Recent { connected: is_connected(&found.path), path: found.path, name: found.name }).collect())
}

/// The assets with everything that a plan needs, so that the database is free while plans are made.
pub fn items(db: &Db, ids: &[i64]) -> Result<Vec<Item>> {
    ids.iter()
        .map(|&id| {
            let details = assets::details(db, id)?;
            let mut links = HashMap::new();
            for lost in &details.lost {
                if let Ok(source) = locate::find(db, details.asset.root_id, lost) {
                    let name = lost.rsplit('/').next().unwrap_or(lost).to_lowercase();
                    links.insert(name, source.path);
                }
            }
            let mut find = db.prepare_cached(
                "SELECT tags.name FROM asset_tags JOIN tags ON tags.id = tag_id WHERE asset_id = ?1 ORDER BY tags.name",
            )?;
            let tags = find.query_map([id], |row| row.get(0))?.collect::<rusqlite::Result<_>>()?;
            let note = db.query_row("SELECT text FROM notes WHERE asset_id = ?1", [id], |row| row.get(0)).optional()?;
            Ok(Item { details, links, looks: Vec::new(), tags, note: note.unwrap_or_default() })
        })
        .collect()
}

/// What happened to an asset and its copy since the import.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Status {
    UpToDate,
    /// The library has something newer.
    Outdated,
    /// Somebody worked on the files in the project.
    ChangedThere,
    BothChanged,
    Removed,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Import {
    pub id: i64,
    pub connection_id: i64,
    pub asset_id: i64,
    pub imported_at: i64,
    pub status: Status,
    /// The files in the project, by what they are for.
    pub targets: Vec<(String, String)>,
}

/// A file as it was at the time of the import.
#[derive(Debug, Clone, PartialEq)]
pub struct Print {
    path: String,
    slot: String,
    size: i64,
    modified: i64,
    hash: Vec<u8>,
}

#[derive(PartialEq, Eq)]
enum Now {
    Same,
    Changed,
    Gone,
}

impl Print {
    /// `path` is how the file is called in the database.
    fn take(at: &Path, path: String, slot: &str) -> Result<Self> {
        let problem = |error: std::io::Error| Error::file("read", at, error);
        let data = std::fs::metadata(at).map_err(problem)?;
        let modified = data.modified().map_or(0, milliseconds);
        Ok(Self { path, slot: slot.into(), size: data.len() as i64, modified, hash: hash(at).map_err(problem)? })
    }

    fn compare(&self, at: &Path) -> Now {
        let Ok(data) = std::fs::metadata(at) else { return Now::Gone };
        if data.len() as i64 != self.size {
            return Now::Changed;
        }
        // Copying a folder or checking it out again gives files a new time.
        let is_same = data.modified().map_or(0, milliseconds) == self.modified || hash(at).is_ok_and(|hash| hash == self.hash);
        if is_same { Now::Same } else { Now::Changed }
    }
}

fn status(project: &Path, sources: &[Print], written: &[Print], own: &[String]) -> Status {
    let paths = |prints: &[Print]| prints.iter().map(|print| print.path.clone()).collect::<BTreeSet<_>>();
    let outdated = if paths(sources) == own.iter().cloned().collect() {
        sources.iter().any(|print| print.compare(Path::new(&print.path)) == Now::Changed)
    } else {
        // Files that only moved are the same as before.
        let before: BTreeSet<_> = sources.iter().map(|print| print.hash.clone()).collect();
        let now: BTreeSet<_> = own.iter().filter_map(|path| hash(Path::new(path)).ok()).collect();
        before != now && !now.is_empty()
    };
    let there: Vec<Now> = written.iter().map(|print| print.compare(&project.join(&print.path))).collect();
    if there.iter().all(|now| *now == Now::Gone) {
        return Status::Removed;
    }
    match (outdated, there.iter().any(|now| *now != Now::Same)) {
        (false, false) => Status::UpToDate,
        (true, false) => Status::Outdated,
        (false, true) => Status::ChangedThere,
        (true, true) => Status::BothChanged,
    }
}

/// The imports into a project, of all assets or of one.
pub fn imports(db: &Db, connection: &Connection, asset: Option<i64>) -> Result<Vec<Import>> {
    let mut find = db.prepare_cached(
        "SELECT id, asset_id, imported_at FROM imports WHERE connection_id = ?1 AND (?2 IS NULL OR asset_id = ?2)",
    )?;
    let mut prints = db.prepare_cached(
        "SELECT path, slot, size, modified, hash, written FROM import_files WHERE import_id = ?1 ORDER BY path",
    )?;
    let mut own = db.prepare_cached(
        "SELECT roots.path, files.path FROM asset_files JOIN files ON files.id = file_id JOIN roots ON roots.id = files.root_id
         WHERE asset_id = ?1 AND NOT files.missing",
    )?;
    let rows = find.query_map(params![connection.id, asset], |row| {
        Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?, row.get::<_, i64>(2)?))
    })?;
    let mut found = Vec::new();
    for row in rows {
        let (id, asset_id, imported_at) = row?;
        let rows = prints.query_map([id], |row| {
            let print = Print {
                path: row.get(0)?,
                slot: row.get(1)?,
                size: row.get(2)?,
                modified: row.get(3)?,
                hash: row.get(4)?,
            };
            Ok((print, row.get::<_, bool>(5)?))
        })?;
        let (written, sources): (Vec<_>, Vec<_>) =
            rows.collect::<rusqlite::Result<Vec<_>>>()?.into_iter().partition(|(_, written)| *written);
        let only = |prints: Vec<(Print, bool)>| prints.into_iter().map(|(print, _)| print).collect::<Vec<_>>();
        let (written, sources) = (only(written), only(sources));
        let rows = own.query_map([asset_id], |row| {
            Ok(join(&row.get::<_, String>(0)?, &row.get::<_, String>(1)?))
        })?;
        let own = rows.collect::<rusqlite::Result<Vec<_>>>()?;
        found.push(Import {
            id,
            connection_id: connection.id,
            asset_id,
            imported_at,
            status: status(&connection.path, &sources, &written, &own),
            targets: written.into_iter().map(|print| (print.slot, print.path)).collect(),
        });
    }
    Ok(found)
}

/// What there is to remember of an import that worked. Reading large files takes time,
/// so this does without the database.
pub fn prints(item: &Item, plan: &Plan, project: &Path) -> Result<(Vec<Print>, Vec<Print>)> {
    let details = &item.details;
    let sources = details.files.iter().filter(|file| !file.missing).filter_map(|file| {
        let path = join(&details.root, &file.path);
        Print::take(Path::new(&path), path.clone(), "").ok()
    });
    let written = plan.steps.iter().map(|step| {
        Print::take(&project.join(&step.target.path), step.target.path.clone(), &step.target.slot)
    });
    Ok((sources.collect(), written.collect::<Result<_>>()?))
}

pub fn remember(
    db: &mut Db,
    connection: &Connection,
    item: &Item,
    (sources, written): (Vec<Print>, Vec<Print>),
    updated: bool,
) -> Result<()> {
    let step = db.transaction()?;
    let asset = item.details.asset.id;
    step.execute("DELETE FROM imports WHERE connection_id = ?1 AND asset_id = ?2", [connection.id, asset])?;
    step.execute(
        "INSERT INTO imports (connection_id, asset_id, imported_at) VALUES (?1, ?2, ?3)",
        [connection.id, asset, now()],
    )?;
    let id = step.last_insert_rowid();
    for (prints, is_written) in [(&sources, false), (&written, true)] {
        for print in prints {
            step.prepare_cached(
                "INSERT INTO import_files (import_id, written, path, slot, size, modified, hash)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            )?
            .execute(params![id, is_written, print.path, print.slot, print.size, print.modified, print.hash])?;
        }
    }
    let files: Vec<&str> = written.iter().map(|print| print.path.as_str()).collect();
    write_history(&step, connection.id, &item.details.asset.name, if updated { "updated" } else { "imported" }, &files.join("\n"))?;
    // The project in the app has all that is used in it.
    step.execute(
        "INSERT OR IGNORE INTO collection_assets (collection_id, asset_id, added_at) VALUES (?1, ?2, ?3)",
        [connection.collection_id, asset, now()],
    )?;
    step.commit()?;
    Ok(())
}

pub fn write_history(db: &Db, connection: i64, name: &str, what: &str, detail: &str) -> Result<()> {
    db.execute(
        "INSERT INTO import_history (connection_id, asset_name, what, detail, at) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![connection, name, what, detail, now()],
    )?;
    Ok(())
}

pub fn keep_options(db: &Db, connection: i64, options: &Options) -> Result<()> {
    let text = serde_json::to_string(options).unwrap_or_default();
    db.execute("UPDATE connections SET options = ?2 WHERE id = ?1", params![connection, text])?;
    Ok(())
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Event {
    pub id: i64,
    pub asset_name: String,
    pub what: String,
    pub detail: String,
    pub at: i64,
}

/// What was done with a project, the latest first.
pub fn history(db: &Db, connection: i64) -> Result<Vec<Event>> {
    let mut find = db.prepare_cached(
        "SELECT id, asset_name, what, detail, at FROM import_history WHERE connection_id = ?1 ORDER BY id DESC LIMIT 500",
    )?;
    let rows = find.query_map([connection], |row| {
        Ok(Event { id: row.get(0)?, asset_name: row.get(1)?, what: row.get(2)?, detail: row.get(3)?, at: row.get(4)? })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// The import of one asset into a project, if there was one.
pub fn import_of(db: &Db, connection: &Connection, asset: i64) -> Result<Option<Import>> {
    Ok(imports(db, connection, Some(asset))?.pop())
}
