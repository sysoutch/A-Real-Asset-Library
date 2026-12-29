//! Finds the files that a model asks for. Many models remember where a texture was
//! on the computer of their maker, so a file with the right name nearby counts too.

use rusqlite::{params, Connection, OptionalExtension};

use crate::assets::{source_of_file, Source};
use crate::formats::{Family, Format};
use crate::{Error, Result};

/// Makes `models/../textures/a.png` into `textures/a.png`. `None` if it leaves the
/// folder.
fn tidy(path: &str) -> Option<String> {
    let mut parts = Vec::new();
    for part in path.split(['/', '\\']) {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            _ => parts.push(part),
        }
    }
    Some(parts.join("/"))
}

/// How many folders two paths have in common, from the start.
fn shared(one: &str, other: &str) -> usize {
    let folders = |path: &str| -> Vec<String> {
        let folder = path.rsplit_once('/').map_or("", |(folder, _)| folder);
        folder.split('/').map(str::to_lowercase).collect()
    };
    folders(one).iter().zip(folders(other)).take_while(|(a, b)| *a == b).count()
}

/// Only files that a scan has found can be had, nothing else of the disk.
pub fn find(db: &Connection, root_id: i64, wanted: &str) -> Result<Source> {
    let gone = || Error::NotFound(format!("{wanted} is not in the library."));
    if let Some(path) = tidy(wanted) {
        let mut exact = db.prepare_cached(
            "SELECT id FROM files WHERE root_id = ?1 AND path = ?2 COLLATE NOCASE AND NOT missing
             ORDER BY path <> ?2",
        )?;
        if let Some(id) = exact.query_row(params![root_id, path], |row| row.get(0)).optional()? {
            return source_of_file(db, id);
        }
    }
    let name = wanted.rsplit(['/', '\\']).next().unwrap_or(wanted);
    let format = Format::of(name).ok_or_else(gone)?;
    let near = by_name(db, root_id, wanted, name)?;
    // Pictures are often saved in another format later, a PSD as a PNG.
    let near = match (near, format.family) {
        (None, Family::Picture) => {
            let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
            by_name(db, root_id, wanted, &format!("{stem}."))?
        }
        (near, _) => near,
    };
    source_of_file(db, near.ok_or_else(gone)?)
}

/// The nearest file with this name, or with this start if it ends with a dot.
fn by_name(db: &Connection, root_id: i64, wanted: &str, name: &str) -> Result<Option<i64>> {
    let mut find = db.prepare_cached(
        "SELECT id, path FROM files WHERE root_id = ?1 AND NOT missing
             AND (path LIKE ?2 ESCAPE '!' OR path LIKE ?3 ESCAPE '!')",
    )?;
    let plain: String = name
        .chars()
        .flat_map(|sign| ['%', '_', '!'].contains(&sign).then_some('!').into_iter().chain([sign]))
        .collect();
    let open = name.ends_with('.');
    let rest = if open { "%" } else { "" };
    let rows = find.query_map(params![root_id, format!("{plain}{rest}"), format!("%/{plain}{rest}")], |row| {
        Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
    })?;
    let mut best: Option<(usize, usize, i64)> = None;
    for row in rows {
        let (id, path) = row?;
        let own = path.rsplit('/').next().unwrap_or(&path);
        let picture = Format::of(own).is_some_and(Format::is_drawn);
        // `stem.` must be followed by an ending only.
        if open && (!picture || own.len() < name.len() || own[name.len()..].contains('.')) {
            continue;
        }
        let depth = path.matches('/').count();
        let fits = shared(wanted, &path);
        if best.is_none_or(|(most, least, _)| (fits, usize::MAX - depth) > (most, usize::MAX - least)) {
            best = Some((fits, depth, id));
        }
    }
    Ok(best.map(|(_, _, id)| id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_stay_inside() {
        assert_eq!(tidy("a/../b\\./c.png").as_deref(), Some("b/c.png"));
        assert_eq!(tidy("../c.png"), None);
    }

    #[test]
    fn near_is_measured_in_folders() {
        assert_eq!(shared("a/b/c.png", "A/b/d/e.png"), 2);
        assert_eq!(shared("c.png", "e.png"), 1);
    }
}
