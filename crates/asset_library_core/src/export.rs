//! Copying assets with all their files into a new folder. The originals are only read.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::Connection;
use serde::Serialize;

use crate::assets::join;
use crate::marks::list;
use crate::{Error, Result};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub from: PathBuf,
    /// Below the new folder, with `/`.
    pub to: String,
    pub size: u64,
}

#[derive(Debug, Default)]
pub struct Plan {
    pub items: Vec<Item>,
    /// Files that are not on the disk any more.
    pub missing: Vec<String>,
}

impl Plan {
    pub fn bytes(&self) -> u64 {
        self.items.iter().map(|item| item.size).sum()
    }
}

#[derive(Debug, Serialize)]
pub struct Exported {
    pub folder: PathBuf,
    pub files: usize,
    pub bytes: u64,
    pub missing: Vec<String>,
}

/// The folder that all of these are in, with a slash at the end if there is one.
fn common_folder(paths: &[String]) -> &str {
    let Some(first) = paths.first() else { return "" };
    let mut common = first.rfind('/').map_or("", |end| &first[..=end]);
    while !paths.iter().all(|path| path.starts_with(common)) {
        let shorter = common.trim_end_matches('/').rfind('/');
        common = shorter.map_or("", |end| &common[..=end]);
    }
    common
}

/// Which files to copy where. Files keep their places among each other, because
/// models find their textures by them.
pub fn plan(db: &Connection, ids: &[i64]) -> Result<Plan> {
    let mut find = db.prepare_cached(
        "SELECT DISTINCT roots.id, roots.path, files.path, files.size, files.missing FROM asset_files
         JOIN files ON files.id = file_id JOIN roots ON roots.id = files.root_id
         WHERE asset_id IN (SELECT value FROM json_each(?1)) ORDER BY roots.id, files.path",
    )?;
    let mut plan = Plan::default();
    let mut roots: BTreeMap<i64, (String, Vec<(String, u64)>)> = BTreeMap::new();
    let mut rows = find.query([list(ids)])?;
    while let Some(row) = rows.next()? {
        let (root, path): (String, String) = (row.get(1)?, row.get(2)?);
        if row.get(4)? {
            plan.missing.push(join(&root, &path));
            continue;
        }
        let size: i64 = row.get(3)?;
        roots.entry(row.get(0)?).or_insert_with(|| (root, Vec::new())).1.push((path, size.max(0) as u64));
    }
    let several = roots.len() > 1;
    let mut names: Vec<String> = Vec::new();
    for (root, files) in roots.into_values() {
        let paths: Vec<String> = files.iter().map(|(path, _)| path.clone()).collect();
        let common = common_folder(&paths);
        // Folders of different roots must not run into each other.
        let below = if several {
            let name = Path::new(&root).file_name().map_or("Files".into(), |name| name.to_string_lossy());
            let taken = |name: &str| names.iter().any(|other| other.eq_ignore_ascii_case(name));
            let name = free_name(&name, taken);
            names.push(name.clone());
            format!("{name}/")
        } else {
            String::new()
        };
        for (path, size) in &files {
            let to = format!("{below}{}", &path[common.len()..]);
            plan.items.push(Item { from: join(&root, path).into(), to, size: *size });
        }
    }
    Ok(plan)
}

/// The name itself, or with the first number that is free.
pub fn free_name(name: &str, taken: impl Fn(&str) -> bool) -> String {
    let mut free = name.to_string();
    let mut number = 2;
    while taken(&free) {
        free = format!("{name} {number}");
        number += 1;
    }
    free
}

/// A name that Windows accepts for a folder.
pub fn folder_name(name: &str) -> String {
    let clean: String = name
        .chars()
        .map(|letter| if letter.is_control() || "<>:\"/\\|?*".contains(letter) { '-' } else { letter })
        .collect();
    let clean = clean.trim().trim_end_matches(['.', ' ']);
    let stem = clean.split('.').next().unwrap_or_default().to_uppercase();
    let numbered = |start: &str| stem.strip_prefix(start).is_some_and(|rest| matches!(rest.as_bytes(), [b'1'..=b'9']));
    match () {
        () if clean.is_empty() => "Assets".into(),
        // Names that Windows keeps for devices.
        () if ["CON", "PRN", "AUX", "NUL"].contains(&stem.as_str()) || numbered("COM") || numbered("LPT") => format!("{clean}_"),
        () => clean.into(),
    }
}

/// Copies into a new folder of `target`. `on_progress` gets the bytes so far and all of
/// them, and says whether to go on. Whoever stops, or runs out of space, finds nothing
/// left behind.
pub fn run(plan: &Plan, target: &Path, name: &str, on_progress: &mut dyn FnMut(u64, u64) -> bool) -> Result<Option<Exported>> {
    if plan.items.is_empty() {
        return Err(Error::Invalid("None of the files are on this computer.".into()));
    }
    if !target.is_dir() {
        return Err(Error::NotFound(format!("The folder {} is not there.", target.display())));
    }
    let folder = target.join(free_name(&folder_name(name), |name| target.join(name).exists()));
    fs::create_dir(&folder).map_err(|error| Error::file("create the folder", &folder, error))?;
    let mut made = Made { files: Vec::new(), folders: vec![folder.clone()] };
    let total = plan.bytes();
    let mut done = 0;
    for item in &plan.items {
        if !on_progress(done, total) {
            made.remove();
            return Ok(None);
        }
        if let Err(error) = made.copy(&folder, item) {
            made.remove();
            return Err(error);
        }
        done += item.size;
    }
    on_progress(total, total);
    Ok(Some(Exported { folder, files: plan.items.len(), bytes: total, missing: plan.missing.clone() }))
}

/// What was written so far, to take exactly that away again.
struct Made {
    files: Vec<PathBuf>,
    folders: Vec<PathBuf>,
}

impl Made {
    fn copy(&mut self, folder: &Path, item: &Item) -> Result<()> {
        let mut to = folder.to_path_buf();
        let mut parts = item.to.split('/').peekable();
        while let Some(part) = parts.next() {
            to.push(part);
            if parts.peek().is_some() && !to.is_dir() {
                fs::create_dir(&to).map_err(|error| Error::file("create the folder", &to, error))?;
                self.folders.push(to.clone());
            }
        }
        self.files.push(to.clone());
        fs::copy(&item.from, &to).map_err(|error| Error::file("copy", &item.from, error))?;
        // A copy of a write-protected file should not be a trap for the next program.
        if let Ok(data) = fs::metadata(&to) {
            let mut rights = data.permissions();
            if rights.readonly() {
                #[allow(clippy::permissions_set_readonly_false)]
                rights.set_readonly(false);
                fs::set_permissions(&to, rights).ok();
            }
        }
        Ok(())
    }

    fn remove(&self) {
        for file in &self.files {
            fs::remove_file(file).ok();
        }
        // Only empty folders go, so nothing of anybody else does.
        for folder in self.folders.iter().rev() {
            fs::remove_dir(folder).ok();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_that_windows_does_not_like() {
        assert_eq!(folder_name("Rocks: large?"), "Rocks- large-");
        assert_eq!(folder_name(" ... "), "Assets");
        assert_eq!(folder_name("con"), "con_");
        assert_eq!(folder_name("com1.old"), "com1.old_");
        assert_eq!(folder_name("Console"), "Console");
    }

    #[test]
    fn the_folder_that_all_share() {
        let paths = |all: &[&str]| all.iter().map(|path| path.to_string()).collect::<Vec<_>>();
        assert_eq!(common_folder(&paths(&["a/b/c.png", "a/b/d/e.png"])), "a/b/");
        assert_eq!(common_folder(&paths(&["a/bc/c.png", "a/b/e.png"])), "a/");
        assert_eq!(common_folder(&paths(&["a/c.png", "e.png"])), "");
    }
}
