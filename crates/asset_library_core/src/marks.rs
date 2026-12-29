//! What the user says about single assets: favorites, tags, notes and which way they look.

use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde::Serialize;

use crate::{now, Error, Result};

const LONGEST_TAG: usize = 40;
const LONGEST_NOTE: usize = 10_000;

/// What some assets have together, to show and change it for all of them.
#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Marks {
    pub favorites: i64,
    pub tags: Vec<TagCount>,
    /// Ids of collections, with how many of the assets are directly in them.
    pub collections: Vec<(i64, i64)>,
    /// Only for one asset alone.
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TagCount {
    pub id: i64,
    pub name: String,
    pub count: i64,
}

/// Ids as one value for `json_each`, however many there are.
pub(crate) fn list(ids: &[i64]) -> String {
    let ids: Vec<String> = ids.iter().map(ToString::to_string).collect();
    format!("[{}]", ids.join(","))
}

pub(crate) fn read_tag(row: &rusqlite::Row) -> rusqlite::Result<TagCount> {
    Ok(TagCount { id: row.get(0)?, name: row.get(1)?, count: row.get(2)? })
}

pub fn of(db: &Connection, ids: &[i64]) -> Result<Marks> {
    let some = list(ids);
    let favorites = db.query_row(
        "SELECT COUNT(*) FROM favorites WHERE asset_id IN (SELECT value FROM json_each(?1))",
        [&some],
        |row| row.get(0),
    )?;
    let mut find = db.prepare_cached(
        "SELECT tags.id, name, COUNT(*) FROM asset_tags JOIN tags ON tags.id = tag_id
         WHERE asset_id IN (SELECT value FROM json_each(?1)) GROUP BY tags.id ORDER BY name COLLATE NOCASE",
    )?;
    let tags = find.query_map([&some], read_tag)?.collect::<rusqlite::Result<_>>()?;
    let mut find = db.prepare_cached(
        "SELECT collection_id, COUNT(*) FROM collection_assets JOIN collections ON collections.id = collection_id
         WHERE asset_id IN (SELECT value FROM json_each(?1))
         GROUP BY 1 ORDER BY NOT is_project, name COLLATE NOCASE",
    )?;
    let rows = find.query_map([&some], |row| Ok((row.get(0)?, row.get(1)?)))?;
    let collections = rows.collect::<rusqlite::Result<_>>()?;
    let note = match ids {
        [id] => db
            .query_row("SELECT text FROM notes WHERE asset_id = ?1", [id], |row| row.get(0))
            .optional()?
            .unwrap_or_default(),
        _ => String::new(),
    };
    Ok(Marks { favorites, tags, collections, note })
}

pub fn set_favorite(db: &Connection, ids: &[i64], on: bool) -> Result<()> {
    let some = list(ids);
    match on {
        true => db.execute(
            "INSERT OR IGNORE INTO favorites (asset_id, added_at)
             SELECT id, ?2 FROM assets WHERE id IN (SELECT value FROM json_each(?1))",
            params![some, now()],
        )?,
        false => db.execute("DELETE FROM favorites WHERE asset_id IN (SELECT value FROM json_each(?1))", [some])?,
    };
    Ok(())
}

/// Shows a model from its other side.
pub fn set_turned(db: &Connection, id: i64, on: bool) -> Result<()> {
    match on {
        true => db.execute("INSERT OR IGNORE INTO turned (asset_id) SELECT id FROM assets WHERE id = ?1", [id])?,
        false => db.execute("DELETE FROM turned WHERE asset_id = ?1", [id])?,
    };
    Ok(())
}

/// An empty note is none.
pub fn set_note(db: &Connection, id: i64, text: &str) -> Result<()> {
    let text = text.trim();
    if text.chars().count() > LONGEST_NOTE {
        return Err(Error::Invalid(format!("A note can have up to {LONGEST_NOTE} letters.")));
    }
    if text.is_empty() {
        db.execute("DELETE FROM notes WHERE asset_id = ?1", [id])?;
        return Ok(());
    }
    let there = db.execute(
        "INSERT INTO notes (asset_id, text) SELECT id, ?2 FROM assets WHERE id = ?1
         ON CONFLICT (asset_id) DO UPDATE SET text = excluded.text",
        params![id, text],
    )?;
    match there {
        0 => Err(Error::NotFound("This asset is not in the library any more.".into())),
        _ => Ok(()),
    }
}

fn checked_tag(name: &str) -> Result<String> {
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    if name.is_empty() {
        return Err(Error::Invalid("A tag needs a name.".into()));
    }
    if name.contains(',') {
        return Err(Error::Invalid("A tag cannot have a comma in it.".into()));
    }
    if name.chars().count() > LONGEST_TAG {
        return Err(Error::Invalid(format!("A tag can have up to {LONGEST_TAG} letters.")));
    }
    Ok(name)
}

/// All tags, with how many assets have them.
pub fn tags(db: &Connection) -> Result<Vec<TagCount>> {
    let mut find = db.prepare_cached(
        "SELECT id, name, (SELECT COUNT(*) FROM asset_tags WHERE tag_id = tags.id) FROM tags
         ORDER BY name COLLATE NOCASE",
    )?;
    let rows = find.query_map([], read_tag)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Adds tags, separated by commas. New ones are made on the way.
pub fn add_tags(db: &mut Connection, ids: &[i64], names: &str) -> Result<()> {
    let names = names.split(',').filter(|name| !name.trim().is_empty());
    let names = names.map(checked_tag).collect::<Result<Vec<_>>>()?;
    if names.is_empty() {
        return Err(Error::Invalid("A tag needs a name.".into()));
    }
    let step = db.transaction()?;
    for name in names {
        step.execute("INSERT OR IGNORE INTO tags (name) VALUES (?1)", [&name])?;
        step.execute(
            "INSERT OR IGNORE INTO asset_tags (asset_id, tag_id)
             SELECT assets.id, tags.id FROM assets, tags
             WHERE assets.id IN (SELECT value FROM json_each(?1)) AND tags.name = ?2",
            params![list(ids), name],
        )?;
    }
    step.commit()?;
    Ok(())
}

/// A tag that no asset has any more is forgotten, so typing errors do not pile up.
pub fn remove_tag(db: &mut Connection, ids: &[i64], tag: i64) -> Result<()> {
    let step = db.transaction()?;
    step.execute(
        "DELETE FROM asset_tags WHERE tag_id = ?2 AND asset_id IN (SELECT value FROM json_each(?1))",
        params![list(ids), tag],
    )?;
    step.execute("DELETE FROM tags WHERE id = ?1 AND id NOT IN (SELECT tag_id FROM asset_tags)", [tag])?;
    step.commit()?;
    Ok(())
}

/// Gives a tag another name. If there is a tag with that name, both become one.
pub fn rename_tag(db: &mut Connection, id: i64, name: &str) -> Result<()> {
    let name = checked_tag(name)?;
    let step = db.transaction()?;
    let other: Option<i64> = step
        .query_row("SELECT id FROM tags WHERE name = ?1 AND id <> ?2", params![name, id], |row| row.get(0))
        .optional()?;
    if let Some(other) = other {
        step.execute(
            "INSERT OR IGNORE INTO asset_tags (asset_id, tag_id) SELECT asset_id, ?2 FROM asset_tags WHERE tag_id = ?1",
            [id, other],
        )?;
        step.execute("DELETE FROM tags WHERE id = ?1", [id])?;
    } else if step.execute("UPDATE tags SET name = ?2 WHERE id = ?1", params![id, name])? == 0 {
        return Err(Error::NotFound("This tag does not exist any more.".into()));
    }
    step.commit()?;
    Ok(())
}

pub fn delete_tag(db: &Connection, id: i64) -> Result<()> {
    db.execute("DELETE FROM tags WHERE id = ?1", [id])?;
    Ok(())
}

/// Gives everything that the user added to one asset to another, which takes its place.
pub(crate) fn hand_over(step: &Transaction, from: i64, to: i64) -> Result<()> {
    for sql in [
        "INSERT OR IGNORE INTO favorites (asset_id, added_at) SELECT ?2, added_at FROM favorites WHERE asset_id = ?1",
        "INSERT OR IGNORE INTO turned (asset_id) SELECT ?2 FROM turned WHERE asset_id = ?1",
        "INSERT INTO notes (asset_id, text) SELECT ?2, text FROM notes WHERE asset_id = ?1
         ON CONFLICT (asset_id) DO UPDATE SET text = notes.text || char(10) || excluded.text
         WHERE notes.text <> excluded.text",
        "INSERT OR IGNORE INTO asset_tags (asset_id, tag_id) SELECT ?2, tag_id FROM asset_tags WHERE asset_id = ?1",
        "INSERT OR IGNORE INTO collection_assets (collection_id, asset_id, added_at)
         SELECT collection_id, ?2, added_at FROM collection_assets WHERE asset_id = ?1",
    ] {
        step.prepare_cached(sql)?.execute([from, to])?;
    }
    Ok(())
}
