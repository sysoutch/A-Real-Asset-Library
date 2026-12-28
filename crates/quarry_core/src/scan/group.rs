//! From files to assets. Files belong together when one names the other.

use std::collections::{HashMap, HashSet};

use rusqlite::{params, Transaction};

use crate::formats::{Family, Format, Kind};
use crate::identify::kind_of;
use crate::{now, words, Result};

struct Row {
    id: i64,
    path: String,
    size: i64,
    modified: i64,
    format: &'static Format,
    pixels: Option<(u32, u32)>,
    missing: bool,
}

/// What is stored of an asset and can change between scans.
#[derive(PartialEq)]
struct State {
    kind: Kind,
    size: i64,
    modified: i64,
    pixels: Option<(u32, u32)>,
    missing: bool,
    lost: i64,
    /// Ids of its files with their roles, in order.
    files: Vec<(i64, &'static str)>,
}

fn role_of(format: &Format) -> &'static str {
    match (format.family, format.id) {
        (Family::Picture, _) => "texture",
        (_, "bin") => "buffer",
        (_, "mtl") => "material",
        _ => "part",
    }
}

pub fn group(step: &Transaction, root_id: i64) -> Result<()> {
    let files = read_files(step, root_id)?;
    let needs = read_needs(step, root_id)?;
    // Windows does not care about upper and lower case, and many models that
    // come from there do not either.
    let places: HashMap<String, usize> = files
        .iter()
        .enumerate()
        .map(|(index, file)| (file.path.to_lowercase(), index))
        .collect();

    let mut owned = HashSet::new();
    let mut found = Vec::new();
    for (index, file) in files.iter().enumerate() {
        let Some(kind) = kind_of(file.format, &file.path, file.pixels) else {
            continue;
        };
        let mut members = vec![index];
        let mut lost = HashSet::new();
        let mut at = 0;
        while let Some(&member) = members.get(at) {
            at += 1;
            for need in needs.get(&files[member].id).into_iter().flatten() {
                let need = need.to_lowercase();
                match places.get(&need) {
                    Some(&other) if !files[other].missing => {
                        if !members.contains(&other) {
                            members.push(other);
                        }
                    }
                    _ => {
                        lost.insert(need);
                    }
                }
            }
        }
        // A model that is gone does not keep its textures to itself.
        if !file.missing {
            owned.extend(members.iter().skip(1).copied());
        }
        found.push((index, kind, members, lost.len() as i64));
    }

    let mut known = read_states(step, root_id)?;
    let time = now();
    for (index, kind, members, lost) in found {
        if owned.contains(&index) {
            continue;
        }
        let file = &files[index];
        let size = members.iter().map(|&member| files[member].size).sum();
        let mut members: Vec<(i64, &'static str)> = members
            .iter()
            .map(|&member| match member == index {
                true => (file.id, "main"),
                false => (files[member].id, role_of(files[member].format)),
            })
            .collect();
        members.sort();
        let state = State {
            kind,
            size,
            modified: file.modified,
            pixels: file.pixels,
            missing: file.missing,
            lost,
            files: members,
        };
        match known.remove(&file.id) {
            Some((id, old)) if old != state => write(step, id, &state)?,
            Some(_) => {}
            None => {
                let id = insert(step, root_id, file, &state, time)?;
                write_files(step, id, &state)?;
            }
        }
    }
    // What is left became part of another asset.
    let mut remove = step.prepare_cached("DELETE FROM assets WHERE id = ?1")?;
    for (id, _) in known.into_values() {
        remove.execute([id])?;
    }
    Ok(())
}

fn insert(step: &Transaction, root_id: i64, file: &Row, state: &State, time: i64) -> Result<i64> {
    let (folder, full) = file.path.rsplit_once('/').unwrap_or(("", &file.path));
    let name = full.rsplit_once('.').map_or(full, |(name, _)| name);
    let mut add = step.prepare_cached(
        "INSERT INTO assets (root_id, file_id, name, folder, format, found_kind, size, file_count,
             width, height, modified, missing, lost_refs, added_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
    )?;
    let id = add.insert(params![
        root_id,
        file.id,
        name,
        folder,
        file.format.id,
        state.kind.key(),
        state.size,
        state.files.len() as i64,
        state.pixels.map(|pixels| pixels.0),
        state.pixels.map(|pixels| pixels.1),
        state.modified,
        state.missing,
        state.lost,
        time,
    ])?;
    let mut index = step.prepare_cached(
        "INSERT INTO asset_search (rowid, name, folder, format) VALUES (?1, ?2, ?3, ?4)",
    )?;
    let format = format!("{} {}", file.format.id, file.format.label);
    index.execute(params![id, words::searchable(name), words::searchable(folder), format])?;
    Ok(id)
}

fn write(step: &Transaction, id: i64, state: &State) -> Result<()> {
    let mut change = step.prepare_cached(
        "UPDATE assets SET found_kind = ?2, size = ?3, file_count = ?4, width = ?5, height = ?6,
             modified = ?7, missing = ?8, lost_refs = ?9
         WHERE id = ?1",
    )?;
    change.execute(params![
        id,
        state.kind.key(),
        state.size,
        state.files.len() as i64,
        state.pixels.map(|pixels| pixels.0),
        state.pixels.map(|pixels| pixels.1),
        state.modified,
        state.missing,
        state.lost,
    ])?;
    step.prepare_cached("DELETE FROM asset_files WHERE asset_id = ?1")?.execute([id])?;
    write_files(step, id, state)
}

fn write_files(step: &Transaction, id: i64, state: &State) -> Result<()> {
    let mut add = step
        .prepare_cached("INSERT INTO asset_files (asset_id, file_id, role) VALUES (?1, ?2, ?3)")?;
    for (file, role) in &state.files {
        add.execute(params![id, file, role])?;
    }
    Ok(())
}

fn pixels(width: Option<u32>, height: Option<u32>) -> Option<(u32, u32)> {
    Some((width?, height?))
}

fn read_files(step: &Transaction, root_id: i64) -> Result<Vec<Row>> {
    let mut all = step.prepare_cached(
        "SELECT id, path, size, modified, format, width, height, missing
         FROM files WHERE root_id = ?1 ORDER BY id",
    )?;
    let rows = all.query_map([root_id], |row| {
        let format: String = row.get(4)?;
        // Formats that a later version left out are skipped.
        Ok(Format::from_id(&format).map(|format| (row.get(0), format, row)).map(|(id, format, row)| {
            Ok::<_, rusqlite::Error>(Row {
                id: id?,
                path: row.get(1)?,
                size: row.get(2)?,
                modified: row.get(3)?,
                format,
                pixels: pixels(row.get(5)?, row.get(6)?),
                missing: row.get(7)?,
            })
        }))
    })?;
    let mut files = Vec::new();
    for row in rows {
        if let Some(file) = row? {
            files.push(file?);
        }
    }
    Ok(files)
}

fn read_needs(step: &Transaction, root_id: i64) -> Result<HashMap<i64, Vec<String>>> {
    let mut all = step.prepare_cached(
        "SELECT file_refs.file_id, file_refs.path FROM file_refs
         JOIN files ON files.id = file_refs.file_id WHERE files.root_id = ?1",
    )?;
    let mut needs: HashMap<i64, Vec<String>> = HashMap::new();
    let rows = all.query_map([root_id], |row| Ok((row.get(0)?, row.get(1)?)))?;
    for row in rows {
        let (id, path) = row?;
        needs.entry(id).or_default().push(path);
    }
    Ok(needs)
}

/// The assets as they are stored, by their main file.
fn read_states(step: &Transaction, root_id: i64) -> Result<HashMap<i64, (i64, State)>> {
    let mut files: HashMap<i64, Vec<(i64, &'static str)>> = HashMap::new();
    let mut all = step.prepare_cached(
        "SELECT asset_files.asset_id, asset_files.file_id, asset_files.role FROM asset_files
         JOIN assets ON assets.id = asset_files.asset_id WHERE assets.root_id = ?1
         ORDER BY asset_files.asset_id, asset_files.file_id",
    )?;
    let mut rows = all.query([root_id])?;
    while let Some(row) = rows.next()? {
        let role: String = row.get(2)?;
        let role = ["main", "texture", "buffer", "material"]
            .into_iter()
            .find(|known| *known == role)
            .unwrap_or("part");
        files.entry(row.get(0)?).or_default().push((row.get(1)?, role));
    }
    let mut all = step.prepare_cached(
        "SELECT id, file_id, found_kind, size, modified, width, height, missing, lost_refs
         FROM assets WHERE root_id = ?1",
    )?;
    let mut states = HashMap::new();
    let mut rows = all.query([root_id])?;
    while let Some(row) = rows.next()? {
        let id: i64 = row.get(0)?;
        let kind: String = row.get(2)?;
        let state = State {
            // An unknown one is different from all, and so is written again.
            kind: Kind::from_key(&kind).unwrap_or(Kind::Reference),
            size: row.get(3)?,
            modified: row.get(4)?,
            pixels: pixels(row.get(5)?, row.get(6)?),
            missing: row.get(7)?,
            lost: row.get(8)?,
            files: files.remove(&id).unwrap_or_default(),
        };
        states.insert(row.get(1)?, (id, state));
    }
    Ok(states)
}
