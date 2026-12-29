//! Lists of assets: filtered, sorted, counted, and one in full.

use std::collections::BTreeMap;
use std::path::PathBuf;

use rusqlite::types::Value;
use rusqlite::{params, params_from_iter, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::formats::{Format, Kind};
use crate::maps::Map;
use crate::materials::{self, TextureMap};
use crate::marks::{read_tag, TagCount};
use crate::models::ModelFacts;
use crate::{collections, copies, words, Error, Result};

/// What to show. Everything left out does not limit.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Filter {
    pub library_id: Option<i64>,
    pub root_id: Option<i64>,
    /// A folder of `root_id`, with all inside of it.
    pub folder: Option<String>,
    pub kind: Option<Kind>,
    pub formats: Vec<String>,
    pub text: String,
    /// The longer side has at least so many pixels.
    pub min_pixels: Option<u32>,
    /// Milliseconds since 1970.
    pub added_after: Option<i64>,
    /// Only assets that are missing, need files that are, or cannot be used as they are.
    pub broken: bool,
    /// Only assets whose main file is also somewhere else.
    pub copies: bool,
    /// How many triangles, from and up to.
    pub triangles: Option<(i64, i64)>,
    pub animated: bool,
    /// With bones.
    pub rigged: bool,
    /// Materials with all of these, alone or packed with others.
    pub maps: Vec<Map>,
    /// At least so many bytes.
    pub min_size: Option<i64>,
    /// Width and height are powers of two, as many engines like it.
    pub power_of_two: bool,
    /// A collection or project, with all inside of it.
    pub collection_id: Option<i64>,
    pub favorites: bool,
    /// Assets that have all of these.
    pub tags: Vec<i64>,
    pub untagged: bool,
    /// With a note.
    pub noted: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Sort {
    #[default]
    Name,
    Added,
    Modified,
    Size,
    Pixels,
    Kind,
    Triangles,
    /// Copies next to each other, the largest first.
    Copies,
}

/// The conditions of a filter as SQL with its values.
struct Where {
    sql: String,
    values: Vec<Value>,
}

impl Where {
    fn and(&mut self, sql: &str, values: impl IntoIterator<Item = Value>) {
        self.sql.push_str(if self.sql.is_empty() { " WHERE " } else { " AND " });
        self.sql.push_str(sql);
        self.values.extend(values);
    }
}

/// Characters that mean something in LIKE.
fn escape_like(text: &str) -> String {
    text.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_")
}

/// One word of the user as a question for FTS5: its parts as beginnings of words.
fn search_for(word: &str) -> Option<String> {
    let parts = words::split(word);
    let quoted: Vec<String> = parts.iter().map(|part| format!("\"{part}\"*")).collect();
    (!quoted.is_empty()).then(|| quoted.join(" AND "))
}

/// Files that no program can use, or that are not what their name says.
const FAULTY: &str = "content IN ('empty', 'mismatch', 'unreadable')";

#[derive(Clone, Copy, PartialEq)]
enum Without {
    Nothing,
    Kind,
    Formats,
}

impl Filter {
    fn to_sql(&self, without: Without) -> Where {
        let mut all = Where { sql: String::new(), values: Vec::new() };
        if let Some(id) = self.root_id {
            all.and("a.root_id = ?", [id.into()]);
        } else if let Some(id) = self.library_id {
            all.and("a.root_id IN (SELECT id FROM roots WHERE library_id = ?)", [id.into()]);
        }
        if let Some(folder) = self.folder.as_ref().filter(|folder| !folder.is_empty()) {
            let inside = format!("{}/%", escape_like(folder));
            all.and("(a.folder = ? OR a.folder LIKE ? ESCAPE '\\')", [folder.clone().into(), inside.into()]);
        }
        if let (Some(kind), true) = (self.kind, without != Without::Kind) {
            all.and("a.kind = ?", [kind.key().to_string().into()]);
        }
        if !self.formats.is_empty() && without != Without::Formats {
            let marks = vec!["?"; self.formats.len()].join(", ");
            let values = self.formats.iter().map(|format| Value::from(format.clone()));
            all.and(&format!("a.format IN ({marks})"), values);
        }
        if let Some(pixels) = self.min_pixels {
            all.and("MAX(a.width, a.height) >= ?", [i64::from(pixels).into()]);
        }
        if let Some(time) = self.added_after {
            all.and("a.added_at >= ?", [time.into()]);
        }
        if self.broken {
            all.and(&format!("(a.missing OR a.lost_refs > 0 OR a.file_id IN (SELECT id FROM files WHERE {FAULTY}))"), []);
        }
        if self.copies {
            all.and(&copies::has_copies(), []);
        }
        let inside = |condition: &str| format!("a.file_id IN (SELECT file_id FROM models WHERE {condition})");
        if let Some((least, most)) = self.triangles {
            all.and(&inside("triangles BETWEEN ? AND ?"), [least.into(), most.into()]);
        }
        if self.animated {
            all.and(&inside("animations > 0"), []);
        }
        if self.rigged {
            all.and(&inside("bones > 0"), []);
        }
        for wanted in &self.maps {
            // Whoever looks for normal maps does not care which way green points.
            let fits = |map: &Map| *map == *wanted || (wanted.is_normal() && map.is_normal());
            let files = Map::ALL.iter().filter(|file| file.parts().iter().any(|(_, map)| fits(map)));
            let keys: Vec<String> = files.map(|file| format!("'{}'", file.key())).collect();
            let keys = keys.join(", ");
            all.and(&format!("a.id IN (SELECT asset_id FROM texture_maps WHERE map IN ({keys}))"), []);
        }
        if let Some(size) = self.min_size {
            all.and("a.size >= ?", [size.into()]);
        }
        if self.power_of_two {
            all.and("a.width > 0 AND a.width & (a.width - 1) = 0 AND a.height & (a.height - 1) = 0", []);
        }
        if let Some(id) = self.collection_id {
            let inside = collections::INSIDE;
            all.and(&format!("a.id IN (SELECT asset_id FROM collection_assets WHERE collection_id {inside})"), [id.into()]);
        }
        if self.favorites {
            all.and("a.id IN (SELECT asset_id FROM favorites)", []);
        }
        for tag in &self.tags {
            all.and("a.id IN (SELECT asset_id FROM asset_tags WHERE tag_id = ?)", [(*tag).into()]);
        }
        if self.untagged {
            all.and("a.id NOT IN (SELECT asset_id FROM asset_tags)", []);
        }
        if self.noted {
            all.and("a.id IN (SELECT asset_id FROM notes)", []);
        }
        // Each word has to be found: at the start of a word in name, folder or
        // format, or anywhere in the name, a tag or the note.
        for word in self.text.split_whitespace() {
            let anywhere = Value::from(format!("%{}%", escape_like(word)));
            let mut found = vec![
                "a.name LIKE ? ESCAPE '\\'",
                "a.id IN (SELECT asset_id FROM asset_tags JOIN tags ON tags.id = tag_id WHERE tags.name LIKE ? ESCAPE '\\')",
                "a.id IN (SELECT asset_id FROM notes WHERE text LIKE ? ESCAPE '\\')",
            ];
            let mut values = vec![anywhere; found.len()];
            if let Some(search) = search_for(word) {
                found.push("a.id IN (SELECT rowid FROM asset_search WHERE asset_search MATCH ?)");
                values.push(search.into());
            }
            all.and(&format!("({})", found.join(" OR ")), values);
        }
        all
    }
}

const TRIANGLES: &str = "(SELECT triangles FROM models WHERE file_id = a.file_id)";

/// The ids of all assets that fit, in order.
pub fn ids(db: &Connection, filter: &Filter, sort: Sort, descending: bool) -> Result<Vec<i64>> {
    let all = filter.to_sql(Without::Nothing);
    let way = if descending { "DESC" } else { "ASC" };
    let by = match sort {
        Sort::Name => String::new(),
        Sort::Added => format!("a.added_at {way}, "),
        Sort::Modified => format!("a.modified {way}, "),
        Sort::Size => format!("a.size {way}, "),
        // Those without pixels come last either way.
        Sort::Pixels => format!("a.width IS NULL, a.width * a.height {way}, "),
        Sort::Kind => format!("a.kind {way}, "),
        Sort::Triangles => format!(
            "{TRIANGLES} IS NULL, {TRIANGLES} {way}, "
        ),
        Sort::Copies => format!(
            "a.size {way}, (SELECT hash FROM files WHERE id = a.file_id), "
        ),
    };
    let names = if sort == Sort::Name { way } else { "ASC" };
    let sql = format!("SELECT a.id FROM assets a{} ORDER BY {by}a.name COLLATE NOCASE {names}, a.id", all.sql);
    let mut find = db.prepare_cached(&sql)?;
    let rows = find.query_map(params_from_iter(all.values), |row| row.get(0))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Asset {
    pub id: i64,
    pub name: String,
    pub kind: String,
    /// The category that the app found, if the user chose another.
    pub found_kind: Option<String>,
    pub format: String,
    pub format_label: String,
    /// Where the main file is, below its root.
    pub path: String,
    pub folder: String,
    pub root_id: i64,
    pub size: i64,
    pub file_count: i64,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub modified: i64,
    pub added_at: i64,
    pub missing: bool,
    pub lost_refs: i64,
    /// The main file is empty, unreadable or not what its name says.
    pub faulty: bool,
    /// Materials made of textures have several, all others 0.
    pub maps: i64,
    pub triangles: Option<i64>,
    /// A picture can be made of it.
    pub picture: bool,
    /// The viewer can open it, and makes its picture too.
    pub solid: bool,
    pub favorite: bool,
    /// The user wants to see it from its other side.
    pub turned: bool,
}

const COLUMNS: &str = "a.id, a.name, a.kind, CASE WHEN a.chosen_kind IS NOT NULL THEN a.found_kind END,
    a.format, a.folder, a.root_id, a.size, a.file_count, a.width, a.height, a.modified, a.added_at,
    a.missing, a.lost_refs,
    EXISTS (SELECT 1 FROM files WHERE id = a.file_id AND content IN ('empty', 'mismatch', 'unreadable')),
    (SELECT COUNT(*) FROM texture_maps WHERE asset_id = a.id),
    (SELECT triangles FROM models WHERE file_id = a.file_id),
    (SELECT picture FROM models WHERE file_id = a.file_id),
    (SELECT path FROM files WHERE id = a.file_id),
    EXISTS (SELECT 1 FROM favorites WHERE asset_id = a.id),
    EXISTS (SELECT 1 FROM turned WHERE asset_id = a.id)";

fn read_asset(row: &rusqlite::Row) -> rusqlite::Result<Asset> {
    let format: String = row.get(4)?;
    let inside: Option<bool> = row.get(18)?;
    let known = Format::from_id(&format);
    let solid = known.is_some_and(Format::is_solid);
    Ok(Asset {
        picture: solid || inside.unwrap_or(false) || known.is_some_and(Format::is_drawn),
        solid,
        path: row.get(19)?,
        favorite: row.get(20)?,
        turned: row.get(21)?,
        id: row.get(0)?,
        name: row.get(1)?,
        kind: row.get(2)?,
        found_kind: row.get(3)?,
        format_label: Format::from_id(&format).map_or(format.clone(), |known| known.label.into()),
        format,
        folder: row.get(5)?,
        root_id: row.get(6)?,
        size: row.get(7)?,
        file_count: row.get(8)?,
        width: row.get(9)?,
        height: row.get(10)?,
        modified: row.get(11)?,
        added_at: row.get(12)?,
        missing: row.get(13)?,
        lost_refs: row.get(14)?,
        faulty: row.get(15)?,
        maps: row.get(16)?,
        triangles: row.get(17)?,
    })
}

/// The assets with these ids, in no special order. Those that are gone are left out.
pub fn some(db: &Connection, ids: &[i64]) -> Result<Vec<Asset>> {
    let mut find = db.prepare_cached(&format!("SELECT {COLUMNS} FROM assets a WHERE a.id = ?1"))?;
    let mut assets = Vec::with_capacity(ids.len());
    for id in ids {
        assets.extend(find.query_row([id], read_asset).optional()?);
    }
    Ok(assets)
}

/// How many assets there are per category and format. Each list ignores its own
/// filter, so it shows what choosing another entry would bring.
#[derive(Debug, Default, Serialize)]
pub struct Counts {
    pub kinds: BTreeMap<String, i64>,
    pub formats: Vec<FormatCount>,
    /// The tags of these assets.
    pub tags: Vec<TagCount>,
}

#[derive(Debug, Serialize)]
pub struct FormatCount {
    pub id: String,
    pub label: String,
    pub count: i64,
}

pub fn counts(db: &Connection, filter: &Filter) -> Result<Counts> {
    let count = |column: &str, without: Without| -> Result<Vec<(String, i64)>> {
        let all = filter.to_sql(without);
        let sql = format!("SELECT a.{column}, COUNT(*) FROM assets a{} GROUP BY 1 ORDER BY 2 DESC, 1", all.sql);
        let mut find = db.prepare_cached(&sql)?;
        let rows = find.query_map(params_from_iter(all.values), |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    };
    let formats = count("format", Without::Formats)?.into_iter().map(|(id, count)| FormatCount {
        label: Format::from_id(&id).map_or(id.clone(), |format| format.label.into()),
        id,
        count,
    });
    let all = filter.to_sql(Without::Nothing);
    let mut find = db.prepare_cached(&format!(
        "SELECT tags.id, tags.name, COUNT(*) FROM asset_tags JOIN tags ON tags.id = tag_id
         WHERE asset_id IN (SELECT a.id FROM assets a{}) GROUP BY 1 ORDER BY 3 DESC, 2 COLLATE NOCASE",
        all.sql
    ))?;
    let tags = find.query_map(params_from_iter(all.values), read_tag)?.collect::<rusqlite::Result<_>>()?;
    Ok(Counts {
        tags,
        kinds: count("kind", Without::Kind)?.into_iter().collect(),
        formats: formats.collect(),
    })
}

/// Only how many assets fit. Much less work than all of `counts`.
pub fn total(db: &Connection, filter: &Filter) -> Result<i64> {
    let all = filter.to_sql(Without::Nothing);
    let mut find = db.prepare_cached(&format!("SELECT COUNT(*) FROM assets a{}", all.sql))?;
    Ok(find.query_row(params_from_iter(all.values), |row| row.get(0))?)
}

/// The folders of a root that have assets directly in them, with how many.
pub fn folders(db: &Connection, root_id: i64) -> Result<Vec<(String, i64)>> {
    let mut find = db.prepare_cached(
        "SELECT folder, COUNT(*) FROM assets WHERE root_id = ?1 GROUP BY folder ORDER BY folder COLLATE NOCASE",
    )?;
    let rows = find.query_map([root_id], |row| Ok((row.get(0)?, row.get(1)?)))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Details {
    #[serde(flatten)]
    pub asset: Asset,
    pub library: String,
    pub root: String,
    /// Where the main file is.
    pub full_path: String,
    pub files: Vec<AssetFile>,
    /// Files that it names and that are not there.
    pub lost: Vec<String>,
    /// What is inside, for models.
    pub model: Option<ModelFacts>,
    pub textures: Vec<TextureMap>,
    pub copies: Vec<copies::Copy>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AssetFile {
    pub path: String,
    pub role: String,
    pub format_label: String,
    pub size: i64,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub content: String,
    pub missing: bool,
}

/// The full path of a file of a root.
pub fn join(root: &str, path: &str) -> String {
    let mut full = PathBuf::from(root);
    full.extend(path.split('/'));
    full.to_string_lossy().into_owned()
}

fn gone() -> Error {
    Error::NotFound("This asset is not in the library any more.".into())
}

pub fn details(db: &Connection, id: i64) -> Result<Details> {
    let asset = some(db, &[id])?.pop().ok_or_else(gone)?;
    let (library, root): (String, String) = db.query_row(
        "SELECT libraries.name, roots.path FROM roots JOIN libraries ON libraries.id = library_id
         WHERE roots.id = ?1",
        [asset.root_id],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    let mut find = db.prepare_cached(
        "SELECT files.path, role, format, size, width, height, content, missing
         FROM asset_files JOIN files ON files.id = file_id WHERE asset_id = ?1
         ORDER BY role <> 'main', role, files.path COLLATE NOCASE",
    )?;
    let rows = find.query_map([id], |row| {
        let format: String = row.get(2)?;
        Ok(AssetFile {
            path: row.get(0)?,
            role: row.get(1)?,
            format_label: Format::from_id(&format).map_or(format, |known| known.label.into()),
            size: row.get(3)?,
            width: row.get(4)?,
            height: row.get(5)?,
            content: row.get(6)?,
            missing: row.get(7)?,
        })
    })?;
    let files = rows.collect::<rusqlite::Result<Vec<_>>>()?;
    let mut find = db.prepare_cached(
        "SELECT DISTINCT r.path FROM file_refs r
         JOIN asset_files ON asset_files.file_id = r.file_id
         WHERE asset_files.asset_id = ?1 AND NOT EXISTS (
             SELECT 1 FROM files f WHERE f.root_id = ?2 AND NOT f.missing
                 AND f.id IN (SELECT file_id FROM asset_files WHERE asset_id = ?1)
                 AND f.path = r.path COLLATE NOCASE)
         ORDER BY 1",
    )?;
    let rows = find.query_map([id, asset.root_id], |row| row.get(0))?;
    let lost = rows.collect::<rusqlite::Result<_>>()?;
    let full_path = files.first().map_or(String::new(), |main| join(&root, &main.path));
    Ok(Details {
        model: read_model(db, id)?,
        textures: materials::maps(db, id)?,
        copies: copies::of_asset(db, id)?,
        asset,
        library,
        root,
        full_path,
        files,
        lost,
    })
}

/// What the main file of an asset has inside, if it is a model.
pub fn read_model(db: &Connection, id: i64) -> Result<Option<ModelFacts>> {
    let mut find = db.prepare_cached(
        "SELECT triangles, vertices, meshes, materials, textures, animations, bones, morphs,
             size_x, size_y, size_z, in_meters, made_with, extensions, required, picture
         FROM models WHERE file_id = (SELECT file_id FROM assets WHERE id = ?1)",
    )?;
    let list = |text: String| text.split(' ').filter(|name| !name.is_empty()).map(String::from).collect();
    let facts = find.query_row([id], |row| {
        let sides: [Option<f64>; 3] = [row.get(8)?, row.get(9)?, row.get(10)?];
        Ok(ModelFacts {
            triangles: row.get(0)?,
            vertices: row.get(1)?,
            meshes: row.get(2)?,
            materials: row.get(3)?,
            textures: row.get(4)?,
            animations: row.get(5)?,
            bones: row.get(6)?,
            morphs: row.get(7)?,
            size: match sides {
                [Some(x), Some(y), Some(z)] => Some([x, y, z]),
                _ => None,
            },
            in_meters: row.get(11)?,
            made_with: row.get(12)?,
            extensions: list(row.get(13)?),
            required: list(row.get(14)?),
            picture: row.get(15)?,
        })
    });
    Ok(facts.optional()?)
}

/// One file, to make a picture of it.
pub struct Source {
    pub file_id: i64,
    pub path: PathBuf,
    pub modified: i64,
    pub format: String,
    pub in_cloud: bool,
    /// Its asset is shown from the other side.
    pub turned: bool,
}

/// The main file of an asset.
pub fn source(db: &Connection, id: i64) -> Result<Source> {
    find_source(db, "(SELECT file_id FROM assets WHERE id = ?1)", id)
}

pub fn source_of_file(db: &Connection, file_id: i64) -> Result<Source> {
    find_source(db, "?1", file_id)
}

fn find_source(db: &Connection, which: &str, id: i64) -> Result<Source> {
    let mut find = db.prepare_cached(&format!(
        "SELECT files.id, roots.path, files.path, files.modified, files.format, content = 'cloud',
             EXISTS (SELECT 1 FROM turned JOIN assets ON assets.id = turned.asset_id WHERE assets.file_id = files.id)
         FROM files JOIN roots ON roots.id = files.root_id WHERE files.id = {which}"
    ))?;
    find.query_row([id], |row| {
        Ok(Source {
            file_id: row.get(0)?,
            path: join(&row.get::<_, String>(1)?, &row.get::<_, String>(2)?).into(),
            modified: row.get(3)?,
            format: row.get(4)?,
            in_cloud: row.get(5)?,
            turned: row.get(6)?,
        })
    })
    .optional()?
    .ok_or_else(gone)
}

/// The root of an asset with its path and the time of its last scan, and the path of
/// the main file.
pub fn place(db: &Connection, id: i64) -> Result<(i64, PathBuf, PathBuf, Option<i64>)> {
    let source = source(db, id)?;
    let mut find = db.prepare_cached(
        "SELECT roots.id, roots.path, roots.scanned_at FROM assets JOIN roots ON roots.id = root_id
         WHERE assets.id = ?1",
    )?;
    let (root, path, scanned) =
        find.query_row([id], |row| Ok((row.get(0)?, row.get::<_, String>(1)?, row.get(2)?)))?;
    Ok((root, path.into(), source.path, scanned))
}

/// The full path of the main file of each asset.
pub fn paths(db: &Connection, ids: &[i64]) -> Result<Vec<String>> {
    ids.iter().map(|&id| Ok(source(db, id)?.path.to_string_lossy().into_owned())).collect()
}

/// Gives assets another category, or with `None` the one that was found.
pub fn choose_kind(db: &mut Connection, ids: &[i64], kind: Option<Kind>) -> Result<()> {
    let step = db.transaction()?;
    {
        // Choosing what was found anyway is no choice, and follows later scans.
        let mut change = step.prepare_cached(
            "UPDATE assets SET chosen_kind = NULLIF(?2, found_kind) WHERE id = ?1",
        )?;
        for id in ids {
            change.execute(params![id, kind.map(Kind::key)])?;
        }
    }
    step.commit()?;
    Ok(())
}
