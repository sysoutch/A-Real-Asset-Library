//! Collections: assets from anywhere under one name, without moving a file. A project
//! is a collection at the top that stands for something the user makes.

use std::collections::HashMap;

use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

use crate::marks::list;
use crate::{now, Error, Result};

const LONGEST_NAME: usize = 80;
const LONGEST_NOTE: usize = 10_000;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Collection {
    pub id: i64,
    pub parent_id: Option<i64>,
    pub name: String,
    pub is_project: bool,
    pub note: String,
    /// With those of the collections inside, each asset once.
    pub assets: i64,
}

/// A collection and all inside of it, as a condition for `collection_id`.
pub(crate) const INSIDE: &str = "IN (WITH RECURSIVE inside (id) AS (
        SELECT id FROM collections WHERE id = ?
        UNION SELECT c.id FROM collections c JOIN inside ON c.parent_id = inside.id)
    SELECT id FROM inside)";

pub fn all(db: &Connection) -> Result<Vec<Collection>> {
    let mut count = db.prepare_cached(
        "WITH RECURSIVE inside (top, id) AS (
             SELECT id, id FROM collections
             UNION SELECT top, c.id FROM collections c JOIN inside ON c.parent_id = inside.id)
         SELECT top, COUNT(DISTINCT asset_id) FROM inside
         JOIN collection_assets ON collection_id = inside.id GROUP BY top",
    )?;
    let rows = count.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
    let counts = rows.collect::<rusqlite::Result<HashMap<i64, i64>>>()?;
    let mut find = db.prepare_cached(
        "SELECT id, parent_id, name, is_project, note FROM collections ORDER BY name COLLATE NOCASE",
    )?;
    let rows = find.query_map([], |row| {
        let id = row.get(0)?;
        Ok(Collection {
            id,
            parent_id: row.get(1)?,
            name: row.get(2)?,
            is_project: row.get(3)?,
            note: row.get(4)?,
            assets: counts.get(&id).copied().unwrap_or(0),
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

fn gone() -> Error {
    Error::NotFound("This collection does not exist any more.".into())
}

fn place(db: &Connection, id: i64) -> Result<(Option<i64>, bool, String)> {
    db.query_row("SELECT parent_id, is_project, name FROM collections WHERE id = ?1", [id], |row| {
        Ok((row.get(0)?, row.get(1)?, row.get(2)?))
    })
    .optional()?
    .ok_or_else(gone)
}

fn checked_name(db: &Connection, name: &str, parent: Option<i64>, project: bool, own: Option<i64>) -> Result<String> {
    let name = name.trim();
    let what = if project { "project" } else { "collection" };
    if name.is_empty() {
        return Err(Error::Invalid(format!("A {what} needs a name.")));
    }
    if name.chars().count() > LONGEST_NAME {
        return Err(Error::Invalid(format!("A name can have up to {LONGEST_NAME} letters.")));
    }
    let taken: Option<i64> = db
        .query_row(
            "SELECT id FROM collections WHERE parent_id IS ?1 AND is_project = ?2 AND name = ?3 COLLATE NOCASE",
            params![parent, project, name],
            |row| row.get(0),
        )
        .optional()?;
    if taken.is_some() && taken != own {
        return Err(Error::Invalid(format!("There is already a {what} named “{name}” here.")));
    }
    Ok(name.into())
}

pub fn create(db: &Connection, name: &str, parent: Option<i64>, project: bool) -> Result<i64> {
    if let Some(parent) = parent {
        if project {
            return Err(Error::Invalid("A project cannot be inside of another one.".into()));
        }
        place(db, parent)?;
    }
    let name = checked_name(db, name, parent, project, None)?;
    db.execute(
        "INSERT INTO collections (parent_id, name, is_project, created_at) VALUES (?1, ?2, ?3, ?4)",
        params![parent, name, project, now()],
    )?;
    Ok(db.last_insert_rowid())
}

pub fn rename(db: &Connection, id: i64, name: &str) -> Result<()> {
    let (parent, project, _) = place(db, id)?;
    let name = checked_name(db, name, parent, project, Some(id))?;
    db.execute("UPDATE collections SET name = ?2 WHERE id = ?1", params![id, name])?;
    Ok(())
}

pub fn set_note(db: &Connection, id: i64, note: &str) -> Result<()> {
    if note.chars().count() > LONGEST_NOTE {
        return Err(Error::Invalid(format!("A note can have up to {LONGEST_NOTE} letters.")));
    }
    match db.execute("UPDATE collections SET note = ?2 WHERE id = ?1", params![id, note.trim()])? {
        0 => Err(gone()),
        _ => Ok(()),
    }
}

/// Puts a collection into another one, or with `None` to the top.
pub fn move_to(db: &Connection, id: i64, parent: Option<i64>) -> Result<()> {
    let (_, project, name) = place(db, id)?;
    if project {
        return Err(Error::Invalid("A project always stays at the top.".into()));
    }
    let mut above = parent;
    while let Some(one) = above {
        if one == id {
            return Err(Error::Invalid(format!("“{name}” cannot be inside of itself.")));
        }
        above = place(db, one)?.0;
    }
    checked_name(db, &name, parent, false, Some(id))?;
    db.execute("UPDATE collections SET parent_id = ?2 WHERE id = ?1", params![id, parent])?;
    Ok(())
}

/// Forgets a collection and those inside. The assets stay in the library.
pub fn remove(db: &Connection, id: i64) -> Result<()> {
    match db.execute("DELETE FROM collections WHERE id = ?1", [id])? {
        0 => Err(gone()),
        _ => Ok(()),
    }
}

/// Says how many were not in it before.
pub fn add(db: &Connection, id: i64, assets: &[i64]) -> Result<usize> {
    place(db, id)?;
    Ok(db.execute(
        "INSERT OR IGNORE INTO collection_assets (collection_id, asset_id, added_at)
         SELECT ?1, id, ?3 FROM assets WHERE id IN (SELECT value FROM json_each(?2))",
        params![id, list(assets), now()],
    )?)
}

/// Takes assets out of a collection. `inside` also takes them out of all inside of it,
/// as they are shown together.
pub fn take_out(db: &Connection, id: i64, assets: &[i64], inside: bool) -> Result<()> {
    let which = if inside { INSIDE } else { "= ?" };
    let sql = format!(
        "DELETE FROM collection_assets WHERE collection_id {which} AND asset_id IN (SELECT value FROM json_each(?))"
    );
    db.execute(&sql, params![id, list(assets)])?;
    Ok(())
}
