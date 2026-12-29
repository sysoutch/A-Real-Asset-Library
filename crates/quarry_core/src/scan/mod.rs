//! Bringing the index of one folder up to date with what is on disk.

pub(crate) mod group;
pub(crate) mod walk;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use rayon::prelude::*;
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

use crate::identify::{look, Content, Facts, READER};
use crate::models::ModelFacts;
use crate::{copies, libraries, measured, now, Error, Result};
use walk::{walk, Found, Walk};

/// So many files are read, then stored together. Small enough to stop quickly,
/// large enough that storing costs little.
const BATCH: usize = 256;
/// Older scans of a folder are forgotten.
const KEPT_SCANS: i64 = 20;
/// A folder full of broken files should not fill the database.
const KEPT_PROBLEMS: usize = 500;

#[derive(Debug, Clone, Serialize)]
pub struct Problem {
    pub path: String,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Stage {
    /// Looking for files. How many there are is not known yet.
    Looking,
    /// Opening the new and changed ones.
    Reading,
    /// Putting files together into assets.
    Sorting,
    /// Looking for files with the same content.
    Comparing,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Progress {
    pub stage: Stage,
    pub done: usize,
    pub total: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    Finished,
    Stopped,
    /// The folder cannot be reached. Nothing was changed.
    Offline,
}

impl Outcome {
    fn key(self) -> &'static str {
        match self {
            Self::Finished => "finished",
            Self::Stopped => "stopped",
            Self::Offline => "offline",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Summary {
    pub outcome: Outcome,
    pub added: usize,
    pub changed: usize,
    /// Files that were there at the last scan and are gone now.
    pub missing: usize,
    pub unchanged: usize,
    pub problems: usize,
}

impl Summary {
    /// Whether somebody who looks at the assets should look again.
    pub fn changed_anything(&self) -> bool {
        self.added + self.changed + self.missing > 0
    }
}

struct Known {
    id: i64,
    format: String,
    size: i64,
    modified: i64,
    missing: bool,
    /// Could not be read last time, or was in the cloud, or an older
    /// version read it, so try again.
    retry: bool,
}

/// Scans one folder. `everything` also reads files again that seem unchanged.
/// What was found before `stop` was set is kept.
pub fn scan(
    db: &mut Connection,
    root_id: i64,
    everything: bool,
    stop: &AtomicBool,
    on_progress: &mut dyn FnMut(Progress),
) -> Result<Summary> {
    let started = now();
    let root: Option<String> = db
        .query_row("SELECT path FROM roots WHERE id = ?1", [root_id], |row| row.get(0))
        .optional()?;
    let root = PathBuf::from(root.ok_or_else(|| {
        Error::NotFound("This folder is not part of a library any more.".into())
    })?);
    let mut summary = Summary {
        outcome: Outcome::Finished,
        added: 0,
        changed: 0,
        missing: 0,
        unchanged: 0,
        problems: 0,
    };

    // Files that did not change are not read again, but what is wrong with them
    // still is. So their problems go on from scan to scan.
    let mut before = libraries::problems(db, root_id)?;
    before.retain(|problem| !problem.path.is_empty());

    // An unplugged disk must not look like thousands of deleted files.
    if let Err(error) = std::fs::read_dir(&root) {
        summary.outcome = Outcome::Offline;
        db.execute("UPDATE roots SET state = 'offline' WHERE id = ?1", [root_id])?;
        before.push(Problem { path: String::new(), message: error.to_string() });
        remember(db, root_id, started, &mut summary, &before)?;
        return Ok(summary);
    }

    on_progress(Progress { stage: Stage::Looking, done: 0, total: 0 });
    let walked = walk(&root, stop, |count| {
        if count % BATCH == 0 {
            on_progress(Progress { stage: Stage::Looking, done: count, total: 0 });
        }
    });
    let Some(Walk { files, mut problems, unread }) = walked else {
        summary.outcome = Outcome::Stopped;
        remember(db, root_id, started, &mut summary, &before)?;
        return Ok(summary);
    };

    let mut known = read_known(db, root_id)?;
    let mut returned = Vec::new();
    let mut to_read = Vec::new();
    let mut same_as_before = HashSet::new();
    for file in files {
        let old = known.remove(&file.path);
        let same = old.as_ref().is_some_and(|old| {
            old.size == file.size && old.modified == file.modified && !old.retry && !everything
        });
        match old {
            Some(old) if same => {
                same_as_before.insert(file.path);
                if old.missing {
                    returned.push(old.id);
                } else {
                    summary.unchanged += 1;
                }
            }
            old => to_read.push((file, old.map(|old| old.id))),
        }
    }
    let is_unread = |path: &str| {
        unread.iter().any(|folder| {
            folder.is_empty()
                || path == folder
                || path.strip_prefix(folder.as_str()).is_some_and(|rest| rest.starts_with('/'))
        })
    };
    follow_moves(db, &mut known, &mut to_read, &is_unread)?;

    before.retain(|problem| same_as_before.contains(&problem.path));
    problems.append(&mut before);
    if !to_read.is_empty() {
        // If the app ends before they are sorted, the next scan has to know.
        db.execute("UPDATE roots SET unsorted = 1 WHERE id = ?1", [root_id])?;
    }
    read_and_store(db, root_id, &root, &to_read, stop, &mut summary, &mut problems, on_progress)?;
    if stop.load(Ordering::Relaxed) {
        summary.outcome = Outcome::Stopped;
    }

    let gone: Vec<i64> = known
        .iter()
        .filter(|(path, old)| !old.missing && !is_unread(path))
        .map(|(_, old)| old.id)
        .collect();
    summary.missing = gone.len();
    summary.changed += returned.len();

    on_progress(Progress { stage: Stage::Sorting, done: 0, total: 0 });
    let step = db.transaction()?;
    {
        let mut mark = step.prepare_cached("UPDATE files SET missing = ?2 WHERE id = ?1")?;
        for id in &gone {
            mark.execute(params![id, true])?;
        }
        for id in &returned {
            mark.execute(params![id, false])?;
        }
    }
    // Rules for sorting may have changed with a new version, so a scan of
    // everything sorts again as well.
    let unsorted: bool =
        step.query_row("SELECT unsorted FROM roots WHERE id = ?1", [root_id], |row| row.get(0))?;
    if summary.changed_anything() || everything || unsorted {
        group::group(&step, root_id)?;
    }
    step.execute("UPDATE roots SET state = 'ready', scanned_at = ?2, unsorted = 0 WHERE id = ?1", [root_id, now()])?;
    step.commit()?;
    if summary.outcome == Outcome::Finished {
        copies::compare(db, stop, &mut |done, total| {
            on_progress(Progress { stage: Stage::Comparing, done, total });
        })?;
    }
    remember(db, root_id, started, &mut summary, &problems)?;
    Ok(summary)
}

fn read_known(db: &Connection, root_id: i64) -> Result<HashMap<String, Known>> {
    let mut all = db.prepare(
        "SELECT path, id, size, modified, missing, content IN ('unreadable', 'cloud') OR reader < ?2, format
         FROM files WHERE root_id = ?1",
    )?;
    let rows = all.query_map([root_id, READER], |row| {
        let known = Known {
            id: row.get(1)?,
            size: row.get(2)?,
            modified: row.get(3)?,
            missing: row.get(4)?,
            retry: row.get(5)?,
            format: row.get(6)?,
        };
        Ok((row.get(0)?, known))
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Files that were moved or renamed stay the same ones, with all that the user said
/// about their assets. The system keeps the time of the last change when it moves a
/// file, so size and time tell which one it was. If several fit, nobody guesses.
fn follow_moves(
    db: &mut Connection,
    known: &mut HashMap<String, Known>,
    to_read: &mut [(Found, Option<i64>)],
    is_unread: &dyn Fn(&str) -> bool,
) -> Result<()> {
    let name = |path: &str| path.rsplit('/').next().unwrap_or(path).to_lowercase();
    let step = db.transaction()?;
    // Without a reader they count as not read yet, in case this scan is stopped.
    // Folders are moved more often than files get a new name, so the name counts first.
    for with_name in [true, false] {
        let key = |path: &str, size: i64, modified: i64, format: &str| {
            (size, modified, format.to_string(), if with_name { name(path) } else { String::new() })
        };
        let mut old: HashMap<_, Vec<String>> = HashMap::new();
        for (path, file) in known.iter().filter(|(path, file)| file.size > 0 && !is_unread(path)) {
            old.entry(key(path, file.size, file.modified, &file.format)).or_default().push(path.clone());
        }
        let mut new: HashMap<_, Vec<usize>> = HashMap::new();
        for (index, (file, id)) in to_read.iter().enumerate() {
            if id.is_none() {
                new.entry(key(&file.path, file.size, file.modified, file.format.id)).or_default().push(index);
            }
        }
        for (key, places) in new {
            let ([index], Some([before])) = (places.as_slice(), old.get(&key).map(Vec::as_slice)) else {
                continue;
            };
            let Some(file) = known.remove(before) else { continue };
            let (found, id) = &mut to_read[*index];
            step.execute("UPDATE files SET path = ?2, reader = 0 WHERE id = ?1", params![file.id, found.path])?;
            *id = Some(file.id);
        }
    }
    step.commit()?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn read_and_store(
    db: &mut Connection,
    root_id: i64,
    root: &Path,
    files: &[(Found, Option<i64>)],
    stop: &AtomicBool,
    summary: &mut Summary,
    problems: &mut Vec<Problem>,
    on_progress: &mut dyn FnMut(Progress),
) -> Result<()> {
    // One core stays free for the window.
    let threads = std::thread::available_parallelism().map_or(1, |all| all.get().max(2) - 1);
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .build()
        .map_err(|error| Error::File(format!("Could not start the scan: {error}")))?;
    let mut done = 0;
    for batch in files.chunks(BATCH) {
        on_progress(Progress { stage: Stage::Reading, done, total: files.len() });
        let facts: Vec<Option<Facts>> = pool.install(|| {
            let look_at = |(file, _): &(Found, Option<i64>)| {
                if stop.load(Ordering::Relaxed) {
                    return None;
                }
                Some(match file.in_cloud {
                    true => Facts::unread(Content::Cloud),
                    false => look(root, &file.path, file.format),
                })
            };
            batch.par_iter().map(look_at).collect()
        });
        let step = db.transaction()?;
        for ((file, id), facts) in batch.iter().zip(facts) {
            let Some(facts) = facts else {
                continue;
            };
            store(&step, root_id, file, *id, &facts)?;
            match id {
                Some(_) => summary.changed += 1,
                None => summary.added += 1,
            }
            if let Some(message) = facts.problem {
                problems.push(Problem { path: file.path.clone(), message });
            }
        }
        step.commit()?;
        done += batch.len();
        if stop.load(Ordering::Relaxed) {
            break;
        }
    }
    Ok(())
}

fn store(db: &Connection, root_id: i64, file: &Found, id: Option<i64>, facts: &Facts) -> Result<()> {
    let (width, height) = facts.pixels.unzip();
    let id = match id {
        Some(id) => {
            let mut change = db.prepare_cached(
                "UPDATE files SET size = ?2, modified = ?3, content = ?4, width = ?5, height = ?6,
                     missing = 0, reader = ?7, sample = NULL, hash = NULL
                 WHERE id = ?1",
            )?;
            let content = facts.content.key();
            change.execute(params![id, file.size, file.modified, content, width, height, READER])?;
            db.prepare_cached("DELETE FROM file_refs WHERE file_id = ?1")?.execute([id])?;
            db.prepare_cached("DELETE FROM models WHERE file_id = ?1")?.execute([id])?;
            id
        }
        None => {
            let mut add = db.prepare_cached(
                "INSERT INTO files (root_id, path, size, modified, format, content, width, height, added_at, reader)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            )?;
            add.insert(params![
                root_id,
                file.path,
                file.size,
                file.modified,
                file.format.id,
                facts.content.key(),
                width,
                height,
                now(),
                READER,
            ])?
        }
    };
    let mut add = db.prepare_cached("INSERT INTO file_refs (file_id, path) VALUES (?1, ?2)")?;
    for need in &facts.needs {
        add.execute(params![id, need])?;
    }
    if let Some(model) = &facts.model {
        store_model(db, id, model)?;
    }
    // The viewer may have measured this file before.
    measured::fill(db, id)
}

fn store_model(db: &Connection, file_id: i64, model: &ModelFacts) -> Result<()> {
    let mut add = db.prepare_cached(
        "INSERT INTO models (file_id, triangles, vertices, meshes, materials, textures, animations,
             bones, morphs, size_x, size_y, size_z, in_meters, made_with, extensions, required, picture)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)",
    )?;
    let side = |axis: usize| model.size.map(|size| size[axis]);
    add.execute(params![
        file_id,
        model.triangles,
        model.vertices,
        model.meshes,
        model.materials,
        model.textures,
        model.animations,
        model.bones,
        model.morphs,
        side(0),
        side(1),
        side(2),
        model.in_meters,
        model.made_with,
        model.extensions.join(" "),
        model.required.join(" "),
        model.picture,
    ])?;
    Ok(())
}

/// Writes down how a scan went.
fn remember(
    db: &mut Connection,
    root_id: i64,
    started: i64,
    summary: &mut Summary,
    problems: &[Problem],
) -> Result<()> {
    summary.problems = problems.len();
    let step = db.transaction()?;
    step.execute(
        "INSERT INTO scans (root_id, started_at, finished_at, outcome, added, changed, missing,
             unchanged, problems)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            root_id,
            started,
            now(),
            summary.outcome.key(),
            summary.added as i64,
            summary.changed as i64,
            summary.missing as i64,
            summary.unchanged as i64,
            summary.problems as i64,
        ],
    )?;
    let id = step.last_insert_rowid();
    {
        let mut add = step.prepare_cached(
            "INSERT INTO scan_problems (scan_id, path, message) VALUES (?1, ?2, ?3)",
        )?;
        for problem in problems.iter().take(KEPT_PROBLEMS) {
            add.execute(params![id, problem.path, problem.message])?;
        }
    }
    step.execute(
        "DELETE FROM scans WHERE root_id = ?1 AND id NOT IN
             (SELECT id FROM scans WHERE root_id = ?1 ORDER BY id DESC LIMIT ?2)",
        [root_id, KEPT_SCANS],
    )?;
    step.commit()?;
    Ok(())
}
