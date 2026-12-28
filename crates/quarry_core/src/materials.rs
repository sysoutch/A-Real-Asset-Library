//! Materials that are made of textures: what the user says about them. What the
//! names say is in [`crate::maps`], and both come together in `scan::group`.

use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde::Serialize;

use crate::maps::{guess, Map};
use crate::scan::group::{group, set_key};
use crate::{Error, Result};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TextureMap {
    pub file_id: i64,
    pub path: String,
    pub map: Map,
    pub by_hand: bool,
    pub modified: i64,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub size: i64,
    pub missing: bool,
}

/// The maps of a material, in the order of [`Map::ALL`].
pub fn maps(db: &Connection, asset_id: i64) -> Result<Vec<TextureMap>> {
    let mut find = db.prepare_cached(
        "SELECT files.id, path, map, by_hand, modified, width, height, size, missing
         FROM texture_maps JOIN files ON files.id = file_id WHERE asset_id = ?1 ORDER BY path",
    )?;
    let rows = find.query_map([asset_id], |row| {
        let map: String = row.get(2)?;
        Ok(TextureMap {
            file_id: row.get(0)?,
            path: row.get(1)?,
            map: Map::from_key(&map).unwrap_or(Map::BaseColor),
            by_hand: row.get(3)?,
            modified: row.get(4)?,
            width: row.get(5)?,
            height: row.get(6)?,
            size: row.get(7)?,
            missing: row.get(8)?,
        })
    })?;
    let mut maps = rows.collect::<rusqlite::Result<Vec<_>>>()?;
    maps.sort_by_key(|one| Map::ALL.iter().position(|map| *map == one.map));
    Ok(maps)
}

fn root_and_key(db: &Connection, asset_id: i64) -> Result<(i64, Option<String>)> {
    db.query_row("SELECT root_id, set_key FROM assets WHERE id = ?1", [asset_id], |row| {
        Ok((row.get(0)?, row.get(1)?))
    })
    .optional()?
    .ok_or_else(|| Error::NotFound("This asset is not in the library any more.".into()))
}

fn choose(step: &Transaction, file_id: i64, key: Option<&str>, map: Option<Map>) -> Result<()> {
    step.prepare_cached(
        "INSERT INTO map_choices (file_id, set_key, map) VALUES (?1, ?2, ?3)
         ON CONFLICT (file_id) DO UPDATE SET set_key = excluded.set_key, map = excluded.map",
    )?
    .execute(params![file_id, key, map.map(Map::key)])?;
    Ok(())
}

/// Says what one texture of a material is for. `None` takes it out of the material.
pub fn set_map(db: &mut Connection, asset_id: i64, file_id: i64, map: Option<Map>) -> Result<()> {
    let (root, key) = root_and_key(db, asset_id)?;
    let key = key.ok_or_else(|| Error::Invalid("This asset is no material made of textures.".into()))?;
    let step = db.transaction()?;
    choose(&step, file_id, map.is_some().then_some(&key), map)?;
    group(&step, root)?;
    step.commit()?;
    Ok(())
}

/// Makes one material of textures, or of materials and more textures. Gives its id.
pub fn combine(db: &mut Connection, asset_ids: &[i64], name: &str) -> Result<i64> {
    let name = name.trim();
    if name.is_empty() || name.contains(['/', '\\']) {
        return Err(Error::Invalid("A material needs a name, without slashes.".into()));
    }
    let step = db.transaction()?;
    let mut files: Vec<(i64, String)> = Vec::new();
    let mut root = None;
    for &id in asset_ids {
        let (own_root, set): (i64, Option<String>) = root_and_key(&step, id)?;
        if *root.get_or_insert(own_root) != own_root {
            return Err(Error::Invalid("Textures of one material have to be in the same folder of a library.".into()));
        }
        let sql = match set {
            Some(_) => "SELECT files.id, path FROM texture_maps JOIN files ON files.id = file_id WHERE asset_id = ?1",
            None => "SELECT files.id, path FROM assets JOIN files ON files.id = file_id
                     WHERE assets.id = ?1 AND kind IN ('texture', 'decal', 'reference', 'hdri')",
        };
        let before = files.len();
        let mut find = step.prepare_cached(sql)?;
        for file in find.query_map([id], |row| Ok((row.get(0)?, row.get(1)?)))? {
            files.push(file?);
        }
        if files.len() == before {
            return Err(Error::Invalid("Only textures can become a material.".into()));
        }
    }
    let (Some(root), Some((_, first))) = (root, files.first()) else {
        return Err(Error::Invalid("Choose the textures first.".into()));
    };
    let folder = first.rsplit_once('/').map_or("", |(folder, _)| folder);
    let key = set_key(folder, name);
    let taken = step
        .query_row(
            "SELECT id FROM assets WHERE root_id = ?1 AND set_key = ?2 COLLATE NOCASE",
            params![root, key],
            |row| row.get::<_, i64>(0),
        )
        .optional()?;
    if taken.is_some_and(|id| !asset_ids.contains(&id)) {
        return Err(Error::Invalid(format!("There is a material with the name {name} in this folder already.")));
    }
    let main = files[0].0;
    for (id, path) in &files {
        let known: Option<String> = step
            .query_row("SELECT map FROM texture_maps WHERE file_id = ?1", [id], |row| row.get(0))
            .optional()?;
        let stem = path.rsplit('/').next().unwrap_or(path);
        let stem = stem.rsplit_once('.').map_or(stem, |(stem, _)| stem);
        let map = known.and_then(|key| Map::from_key(&key)).or_else(|| guess(stem).map(|guess| guess.map));
        choose(&step, *id, Some(&key), Some(map.unwrap_or(Map::BaseColor)))?;
    }
    group(&step, root)?;
    let id = step.query_row("SELECT asset_id FROM texture_maps WHERE file_id = ?1", [main], |row| row.get(0))?;
    step.commit()?;
    Ok(id)
}

/// Takes materials apart, so that each texture stands for itself again.
pub fn split(db: &mut Connection, asset_ids: &[i64]) -> Result<()> {
    change_all(db, asset_ids, |step, file| choose(step, file, None, None))
}

/// Forgets what the user said about materials. Their names count again.
pub fn forget_choices(db: &mut Connection, asset_ids: &[i64]) -> Result<()> {
    change_all(db, asset_ids, |step, file| {
        step.execute("DELETE FROM map_choices WHERE file_id = ?1", [file])?;
        Ok(())
    })
}

fn change_all(
    db: &mut Connection,
    asset_ids: &[i64],
    change: impl Fn(&Transaction, i64) -> Result<()>,
) -> Result<()> {
    let step = db.transaction()?;
    let mut roots = Vec::new();
    for &id in asset_ids {
        roots.push(root_and_key(&step, id)?.0);
        let mut find = step.prepare_cached(
            "SELECT file_id FROM texture_maps WHERE asset_id = ?1
             UNION SELECT file_id FROM assets WHERE id = ?1 AND set_key IS NULL",
        )?;
        let files = find.query_map([id], |row| row.get(0))?.collect::<rusqlite::Result<Vec<i64>>>()?;
        for file in files {
            change(&step, file)?;
        }
    }
    roots.sort_unstable();
    roots.dedup();
    for root in roots {
        group(&step, root)?;
    }
    step.commit()?;
    Ok(())
}
