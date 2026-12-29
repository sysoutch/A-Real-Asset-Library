//! From files to assets. Files belong together when one names the other, and
//! textures when their names say that they are maps of the same material.

use std::collections::{BTreeMap, HashMap, HashSet};

use rusqlite::{params, OptionalExtension, Transaction};

use crate::formats::{Family, Format, Kind};
use crate::identify::kind_of;
use crate::maps::{guess, other_letter, Map};
use crate::marks::hand_over;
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
    name: String,
    folder: String,
    /// Only for materials made of textures.
    set_key: Option<String>,
    kind: Kind,
    size: i64,
    modified: i64,
    pixels: Option<(u32, u32)>,
    missing: bool,
    lost: i64,
    /// Ids of its files with their roles, in order.
    files: Vec<(i64, &'static str)>,
    /// What each texture of a material is for, and whether the user said so.
    maps: Vec<(i64, Map, bool)>,
}

/// Textures that make a material together, as places in the list of files.
struct Set {
    key: String,
    members: Vec<(usize, Map, bool)>,
    /// Something is called "mask", which means nothing next to a color alone.
    unsure: bool,
}

/// The name of a material in the database: where its textures are, and what
/// their names have in common.
pub fn set_key(folder: &str, name: &str) -> String {
    format!("{folder}/{name}")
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
    let free = found.iter().filter(|(index, ..)| !owned.contains(index)).map(|(index, kind, ..)| (*index, *kind));
    let sets = find_sets(&files, free.collect(), &read_choices(step, root_id)?);
    // Materials first, because they may hand over textures to stand alone again.
    for set in sets {
        owned.extend(set.members.iter().map(|(index, ..)| *index));
        let (main, state) = state_of_set(&files, &set);
        let main = files[main].id;
        let old = known
            .iter()
            .find(|(_, (_, old))| old.set_key.as_ref().is_some_and(|key| key.eq_ignore_ascii_case(&set.key)))
            .map(|(&file, _)| file)
            .or_else(|| known.contains_key(&main).then_some(main))
            .or_else(|| state.files.iter().map(|(file, _)| *file).find(|file| known.contains_key(file)));
        match old.and_then(|old| known.remove(&old).map(|(id, state)| (old, id, state))) {
            Some((old_main, id, old)) => {
                if old_main != main {
                    // The material stays the same one, with all that the user added to it,
                    // when it gets another main file.
                    if let Some((other, _)) = known.remove(&main) {
                        hand_over(step, other, id)?;
                        step.execute("DELETE FROM assets WHERE id = ?1", [other])?;
                    }
                    step.execute("UPDATE assets SET file_id = ?2 WHERE id = ?1", [id, main])?;
                }
                if old_main != main || old != state {
                    write(step, id, &state)?;
                }
            }
            None => {
                let file = files.iter().find(|file| file.id == main).expect("it is one of them");
                insert(step, root_id, file, &state, time)?;
            }
        }
    }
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
            name: file.stem().to_string(),
            folder: file.place().0.to_string(),
            set_key: None,
            kind,
            size,
            modified: file.modified,
            pixels: file.pixels,
            missing: file.missing,
            lost,
            files: members,
            maps: Vec::new(),
        };
        match known.remove(&file.id) {
            Some((id, old)) if old != state => write(step, id, &state)?,
            Some(_) => {}
            None => insert(step, root_id, file, &state, time)?,
        }
    }
    // What is left became part of another asset.
    let mut remove = step.prepare_cached("DELETE FROM assets WHERE id = ?1")?;
    let mut heir = step.prepare_cached(
        "SELECT asset_id FROM texture_maps WHERE file_id = (SELECT file_id FROM assets WHERE id = ?1)",
    )?;
    for (id, _) in known.into_values() {
        // A texture that is in a material now leaves its tags and the rest to it.
        if let Some(material) = heir.query_row([id], |row| row.get(0)).optional()? {
            hand_over(step, id, material)?;
        }
        remove.execute([id])?;
    }
    Ok(())
}

impl Row {
    /// Folder and name.
    fn place(&self) -> (&str, &str) {
        self.path.rsplit_once('/').unwrap_or(("", &self.path))
    }

    /// The name without its ending.
    fn stem(&self) -> &str {
        let (_, name) = self.place();
        name.rsplit_once('.').map_or(name, |(stem, _)| stem)
    }
}

/// What the user said about a file: the material it belongs to, if any.
type Choices = HashMap<i64, Option<(String, Map)>>;

/// Puts textures together. `free` are the files that no model needs.
fn find_sets(files: &[Row], free: Vec<(usize, Kind)>, choices: &Choices) -> Vec<Set> {
    let mut sets: BTreeMap<String, Set> = BTreeMap::new();
    let mut add = |key: String, index: usize, map: Map, by_hand: bool, unsure: bool| {
        let new = || Set { key: key.clone(), members: Vec::new(), unsure: false };
        let set = sets.entry(key.to_lowercase()).or_insert_with(new);
        set.members.push((index, map, by_hand));
        set.unsure |= unsure;
    };
    // What the user did not say anything about, and what may be a map.
    let open: Vec<usize> = free
        .into_iter()
        .filter(|(index, kind)| match choices.get(&files[*index].id) {
            Some(Some((key, map))) => {
                add(key.clone(), *index, *map, true, false);
                false
            }
            Some(None) => false,
            None => files[*index].format.family == Family::Picture && matches!(kind, Kind::Texture | Kind::Decal),
        })
        .map(|(index, _)| index)
        .collect();
    let letters: HashSet<String> = open
        .iter()
        .filter_map(|&index| {
            let base = other_letter(files[index].stem())?;
            Some(set_key(files[index].place().0, &base).to_lowercase())
        })
        .collect();
    let mut plain = HashMap::new();
    for &index in &open {
        let file = &files[index];
        let (folder, _) = file.place();
        plain.insert(set_key(folder, file.stem()).to_lowercase(), index);
        let Some(guess) = guess(file.stem()) else { continue };
        let key = match guess.base.as_str() {
            // "oak/normal.png" belongs to "oak".
            "" => set_key(folder, folder.rsplit('/').next().unwrap_or(folder)),
            base => set_key(folder, base),
        };
        if !key.ends_with('/') && !(guess.vague && letters.contains(&key.to_lowercase())) {
            let unsure = guess.vague && guess.map == Map::MaskMap;
            add(key, index, guess.map, false, unsure);
        }
    }
    // "brick.png" next to "brick_normal.png" is the color, also if it is called "metal.png".
    let mut moved = HashSet::new();
    for (key, set) in &mut sets {
        let has_color = set.members.iter().any(|(_, map, _)| *map == Map::BaseColor);
        if let (false, Some(&index)) = (has_color, plain.get(key)) {
            if set.members.iter().all(|(member, ..)| *member != index) {
                set.members.push((index, Map::BaseColor, false));
                moved.insert((key.clone(), index));
            }
        }
    }
    for (key, set) in &mut sets {
        set.members.retain(|(index, ..)| {
            moved.contains(&(key.clone(), *index)) || !moved.iter().any(|(_, other)| other == index)
        });
    }
    sets.into_values().filter(is_material).collect()
}

/// Two pictures that share a name are not a material yet, such as a sprite and its mask.
fn is_material(set: &Set) -> bool {
    let has = |wanted: &dyn Fn(Map) -> bool| set.members.iter().any(|(_, map, _)| wanted(*map));
    let sorts: HashSet<Map> = set.members.iter().map(|(_, map, _)| *map).collect();
    let weak = |map| matches!(map, Map::BaseColor | Map::Opacity | Map::Emission)
        || (map == Map::MaskMap && set.unsure);
    set.members.iter().any(|(.., by_hand)| *by_hand)
        || (sorts.len() >= 2 && has(&Map::is_normal))
        || (has(&|map| map == Map::BaseColor) && has(&|map| !weak(map)))
        || sorts.len() >= 3
}

/// The state of a material, and which file stands for it.
fn state_of_set(files: &[Row], set: &Set) -> (usize, State) {
    let rank = |map: &Map| Map::ALL.iter().position(|known| known == map);
    // The color shows best what it is. Files that are gone come last.
    let main = set
        .members
        .iter()
        .min_by_key(|(index, map, _)| (files[*index].missing, rank(map), &files[*index].path))
        .expect("a set is never empty")
        .0;
    let own = || set.members.iter().map(|(index, ..)| &files[*index]);
    let missing = own().all(|file| file.missing);
    let is_decal = own().any(|file| kind_of(file.format, &file.path, file.pixels) == Some(Kind::Decal));
    let mut members: Vec<_> = set
        .members
        .iter()
        .map(|(index, ..)| (files[*index].id, if *index == main { "main" } else { "texture" }))
        .collect();
    members.sort();
    let mut maps: Vec<_> =
        set.members.iter().map(|(index, map, by_hand)| (files[*index].id, *map, *by_hand)).collect();
    maps.sort_by_key(|(file, ..)| *file);
    let state = State {
        name: set.key.rsplit('/').next().unwrap_or(&set.key).to_string(),
        folder: files[main].place().0.to_string(),
        set_key: Some(set.key.clone()),
        kind: if is_decal { Kind::Decal } else { Kind::Material },
        size: own().map(|file| file.size).sum(),
        modified: files[main].modified,
        pixels: files[main].pixels,
        missing,
        lost: if missing { 0 } else { own().filter(|file| file.missing).count() as i64 },
        files: members,
        maps,
    };
    (main, state)
}

fn insert(step: &Transaction, root_id: i64, file: &Row, state: &State, time: i64) -> Result<()> {
    let mut add = step.prepare_cached(
        "INSERT INTO assets (root_id, file_id, name, folder, format, found_kind, size, file_count,
             width, height, modified, missing, lost_refs, added_at, set_key)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
    )?;
    let id = add.insert(params![
        root_id,
        file.id,
        state.name,
        state.folder,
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
        state.set_key,
    ])?;
    let mut index = step.prepare_cached(
        "INSERT INTO asset_search (rowid, name, folder, format) VALUES (?1, ?2, ?3, ?4)",
    )?;
    let format = format!("{} {}", file.format.id, file.format.label);
    index.execute(params![id, words::searchable(&state.name), words::searchable(&state.folder), format])?;
    write_files(step, id, state)
}

fn write(step: &Transaction, id: i64, state: &State) -> Result<()> {
    let mut change = step.prepare_cached(
        "UPDATE assets SET found_kind = ?2, size = ?3, file_count = ?4, width = ?5, height = ?6,
             modified = ?7, missing = ?8, lost_refs = ?9, name = ?10, set_key = ?11, folder = ?12,
             format = (SELECT format FROM files WHERE id = assets.file_id)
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
        state.name,
        state.set_key,
        state.folder,
    ])?;
    step.prepare_cached("UPDATE asset_search SET name = ?2, folder = ?3 WHERE rowid = ?1")?
        .execute(params![id, words::searchable(&state.name), words::searchable(&state.folder)])?;
    step.prepare_cached("DELETE FROM asset_files WHERE asset_id = ?1")?.execute([id])?;
    step.prepare_cached("DELETE FROM texture_maps WHERE asset_id = ?1")?.execute([id])?;
    write_files(step, id, state)
}

fn write_files(step: &Transaction, id: i64, state: &State) -> Result<()> {
    let mut add = step
        .prepare_cached("INSERT INTO asset_files (asset_id, file_id, role) VALUES (?1, ?2, ?3)")?;
    for (file, role) in &state.files {
        add.execute(params![id, file, role])?;
    }
    let mut add = step.prepare_cached(
        "INSERT INTO texture_maps (asset_id, file_id, map, by_hand) VALUES (?1, ?2, ?3, ?4)",
    )?;
    for (file, map, by_hand) in &state.maps {
        add.execute(params![id, file, map.key(), by_hand])?;
    }
    Ok(())
}

fn read_choices(step: &Transaction, root_id: i64) -> Result<Choices> {
    let mut all = step.prepare_cached(
        "SELECT file_id, set_key, map FROM map_choices JOIN files ON files.id = file_id
         WHERE root_id = ?1",
    )?;
    let rows = all.query_map([root_id], |row| {
        let (key, map): (Option<String>, Option<String>) = (row.get(1)?, row.get(2)?);
        let map = map.and_then(|map| Map::from_key(&map));
        Ok((row.get(0)?, key.zip(map)))
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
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
    let mut maps: HashMap<i64, Vec<(i64, Map, bool)>> = HashMap::new();
    let mut all = step.prepare_cached(
        "SELECT asset_id, texture_maps.file_id, map, by_hand FROM texture_maps
         JOIN assets ON assets.id = asset_id WHERE root_id = ?1 ORDER BY 1, 2",
    )?;
    let mut rows = all.query([root_id])?;
    while let Some(row) = rows.next()? {
        let map: String = row.get(2)?;
        if let Some(map) = Map::from_key(&map) {
            maps.entry(row.get(0)?).or_default().push((row.get(1)?, map, row.get(3)?));
        }
    }
    let mut all = step.prepare_cached(
        "SELECT id, file_id, found_kind, size, modified, width, height, missing, lost_refs, name, set_key, folder
         FROM assets WHERE root_id = ?1",
    )?;
    let mut states = HashMap::new();
    let mut rows = all.query([root_id])?;
    while let Some(row) = rows.next()? {
        let id: i64 = row.get(0)?;
        let kind: String = row.get(2)?;
        let state = State {
            name: row.get(9)?,
            set_key: row.get(10)?,
            folder: row.get(11)?,
            maps: maps.remove(&id).unwrap_or_default(),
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
