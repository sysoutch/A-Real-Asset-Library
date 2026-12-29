//! Libraries and the folders that belong to them. Removing one only removes
//! what the app knows about it, never a file of the user.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

use crate::scan::group::group;
use crate::scan::Problem;
use crate::{now, Error, Result};

const LONGEST_NAME: usize = 80;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Library {
    pub id: i64,
    pub name: String,
    pub roots: Vec<Root>,
    /// How many assets of each category there are.
    pub kinds: BTreeMap<String, i64>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Root {
    pub id: i64,
    pub library_id: i64,
    pub path: String,
    pub state: String,
    pub scanned_at: Option<i64>,
    pub assets: i64,
    pub missing: i64,
    /// Files that made trouble in the last scan.
    pub problems: i64,
}

pub fn all(db: &Connection) -> Result<Vec<Library>> {
    let mut find = db.prepare_cached("SELECT id, name FROM libraries ORDER BY name COLLATE NOCASE")?;
    let rows = find.query_map([], |row| {
        Ok(Library { id: row.get(0)?, name: row.get(1)?, roots: Vec::new(), kinds: BTreeMap::new() })
    })?;
    let mut libraries = rows.collect::<rusqlite::Result<Vec<_>>>()?;

    let mut find = db.prepare_cached(
        "SELECT roots.id, library_id, path, state, scanned_at,
             (SELECT COUNT(*) FROM assets WHERE root_id = roots.id),
             (SELECT COUNT(*) FROM assets WHERE root_id = roots.id AND missing),
             COALESCE((SELECT problems FROM scans WHERE root_id = roots.id ORDER BY id DESC LIMIT 1), 0)
         FROM roots ORDER BY path COLLATE NOCASE",
    )?;
    let rows = find.query_map([], |row| {
        Ok(Root {
            id: row.get(0)?,
            library_id: row.get(1)?,
            path: row.get(2)?,
            state: row.get(3)?,
            scanned_at: row.get(4)?,
            assets: row.get(5)?,
            missing: row.get(6)?,
            problems: row.get(7)?,
        })
    })?;
    for root in rows {
        let root = root?;
        if let Some(library) = libraries.iter_mut().find(|library| library.id == root.library_id) {
            library.roots.push(root);
        }
    }

    let mut count = db.prepare_cached(
        "SELECT roots.library_id, assets.kind, COUNT(*) FROM assets
         JOIN roots ON roots.id = assets.root_id GROUP BY 1, 2",
    )?;
    let mut rows = count.query([])?;
    while let Some(row) = rows.next()? {
        let id: i64 = row.get(0)?;
        if let Some(library) = libraries.iter_mut().find(|library| library.id == id) {
            library.kinds.insert(row.get(1)?, row.get(2)?);
        }
    }
    Ok(libraries)
}

fn checked_name(db: &Connection, name: &str, own: Option<i64>) -> Result<String> {
    let name = name.trim();
    if name.is_empty() {
        return Err(Error::Invalid("A library needs a name.".into()));
    }
    if name.chars().count() > LONGEST_NAME {
        return Err(Error::Invalid(format!("A name can have up to {LONGEST_NAME} letters.")));
    }
    let taken: Option<i64> = db
        .query_row("SELECT id FROM libraries WHERE name = ?1", [name], |row| row.get(0))
        .optional()?;
    if taken.is_some() && taken != own {
        return Err(Error::Invalid(format!("There is already a library named “{name}”.")));
    }
    Ok(name.into())
}

pub fn create(db: &Connection, name: &str) -> Result<i64> {
    let name = checked_name(db, name, None)?;
    db.execute("INSERT INTO libraries (name, created_at) VALUES (?1, ?2)", params![name, now()])?;
    Ok(db.last_insert_rowid())
}

pub fn rename(db: &Connection, id: i64, name: &str) -> Result<()> {
    let name = checked_name(db, name, Some(id))?;
    changed(db.execute("UPDATE libraries SET name = ?2 WHERE id = ?1", params![id, name])?, "library")
}

pub fn remove(db: &Connection, id: i64) -> Result<()> {
    changed(db.execute("DELETE FROM libraries WHERE id = ?1", [id])?, "library")
}

fn changed(rows: usize, what: &str) -> Result<()> {
    match rows {
        0 => Err(Error::NotFound(format!("This {what} does not exist any more."))),
        _ => Ok(()),
    }
}

/// The full path of a folder that exists, always written the same way.
fn checked_folder(path: &Path) -> Result<PathBuf> {
    let full = std::path::absolute(path).map_err(|error| Error::file("find", path, error))?;
    if !full.is_dir() {
        let problem = match full.exists() {
            true => "is a file. Choose the folder that it is in.",
            false => "does not exist.",
        };
        return Err(Error::Invalid(format!("{} {problem}", full.display())));
    }
    std::fs::read_dir(&full).map_err(|error| Error::file("open", &full, error))?;
    // Without a slash at the end, but "C:\" needs its own.
    Ok(full.components().collect())
}

/// Whether one folder is the other, or lies in it.
fn overlap(a: &Path, b: &Path) -> bool {
    let parts = |path: &Path| -> Vec<String> {
        let parts = path.components().map(|part| part.as_os_str().to_string_lossy().into_owned());
        match cfg!(windows) {
            true => parts.map(|part| part.to_lowercase()).collect(),
            false => parts.collect(),
        }
    };
    parts(a).iter().zip(&parts(b)).all(|(a, b)| a == b)
}

/// The same files twice in one library would only confuse.
fn check_overlap(db: &Connection, library_id: i64, folder: &Path, own: Option<i64>) -> Result<()> {
    let mut find = db.prepare("SELECT id, path FROM roots WHERE library_id = ?1")?;
    let mut rows = find.query([library_id])?;
    while let Some(row) = rows.next()? {
        let id: i64 = row.get(0)?;
        let other = PathBuf::from(row.get::<_, String>(1)?);
        if Some(id) == own || !overlap(folder, &other) {
            continue;
        }
        let other_name = other.display();
        return Err(Error::Invalid(if folder.components().count() < other.components().count() {
            format!("This library already has {other_name}, which is inside of this folder. Remove that one first.")
        } else {
            format!("This library already has {other_name}, and with it this folder.")
        }));
    }
    Ok(())
}

pub fn add_root(db: &Connection, library_id: i64, folder: &Path) -> Result<i64> {
    let folder = checked_folder(folder)?;
    db.query_row("SELECT id FROM libraries WHERE id = ?1", [library_id], |_| Ok(()))
        .optional()?
        .ok_or_else(|| Error::NotFound("This library does not exist any more.".into()))?;
    check_overlap(db, library_id, &folder, None)?;
    let path = folder.to_string_lossy();
    db.execute("INSERT INTO roots (library_id, path) VALUES (?1, ?2)", params![library_id, path])?;
    Ok(db.last_insert_rowid())
}

pub fn remove_root(db: &Connection, id: i64) -> Result<()> {
    changed(db.execute("DELETE FROM roots WHERE id = ?1", [id])?, "folder")
}

pub fn root_path(db: &Connection, id: i64) -> Result<PathBuf> {
    db.query_row("SELECT path FROM roots WHERE id = ?1", [id], |row| row.get::<_, String>(0))
        .optional()?
        .map(PathBuf::from)
        .ok_or_else(|| Error::NotFound("This folder is not part of a library any more.".into()))
}

/// Puts a folder with all it holds into another library.
pub fn move_root(db: &Connection, id: i64, library_id: i64) -> Result<()> {
    let folder = root_path(db, id)?;
    check_overlap(db, library_id, &folder, Some(id))?;
    changed(
        db.execute("UPDATE roots SET library_id = ?2 WHERE id = ?1", [id, library_id])?,
        "folder",
    )
}

/// The user moved the folder on disk. Paths inside of it are the same, so
/// everything that is known about its files stays.
pub fn relocate_root(db: &Connection, id: i64, folder: &Path) -> Result<()> {
    let folder = checked_folder(folder)?;
    let library: i64 = db
        .query_row("SELECT library_id FROM roots WHERE id = ?1", [id], |row| row.get(0))
        .optional()?
        .ok_or_else(|| Error::NotFound("This folder is not part of a library any more.".into()))?;
    check_overlap(db, library, &folder, Some(id))?;
    let path = folder.to_string_lossy();
    changed(db.execute("UPDATE roots SET path = ?2 WHERE id = ?1", params![id, path])?, "folder")
}

/// Forgets files that are gone. Returns how many assets went with them.
pub fn forget_missing(db: &mut Connection, root_id: i64) -> Result<usize> {
    let step = db.transaction()?;
    let count = step.query_row(
        "SELECT COUNT(*) FROM assets WHERE root_id = ?1 AND missing",
        [root_id],
        |row| row.get::<_, i64>(0),
    )?;
    step.execute("DELETE FROM files WHERE root_id = ?1 AND missing", [root_id])?;
    // A material may have lost one of its maps.
    group(&step, root_id)?;
    step.commit()?;
    Ok(count as usize)
}

/// What made trouble in the last scan of a folder.
pub fn problems(db: &Connection, root_id: i64) -> Result<Vec<Problem>> {
    let mut find = db.prepare_cached(
        "SELECT path, message FROM scan_problems
         WHERE scan_id = (SELECT MAX(id) FROM scans WHERE root_id = ?1) ORDER BY path",
    )?;
    let rows = find.query_map([root_id], |row| {
        Ok(Problem { path: row.get(0)?, message: row.get(1)? })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_overlap_by_whole_names() {
        assert!(overlap(Path::new("/a/b"), Path::new("/a/b/c")));
        assert!(overlap(Path::new("/a/b"), Path::new("/a/b")));
        assert!(!overlap(Path::new("/a/b"), Path::new("/a/bc")));
    }
}
