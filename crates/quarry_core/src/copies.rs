//! Finding files with the same content. Reading a whole library for that would take
//! long, so a file is only opened if another has the same size, and only read to the
//! end if the samples of both are the same too.

use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use rayon::prelude::*;
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

use crate::{assets, Result};

/// How much is read at the start, in the middle and at the end.
const SAMPLE: u64 = 16 << 10;
/// Hashed together, then stored together.
const BATCH: usize = 64;
/// More at once would only make the disk slower.
const THREADS: usize = 4;

struct Candidate {
    id: i64,
    size: i64,
    path: PathBuf,
}

fn sample(path: &Path) -> std::io::Result<Vec<u8>> {
    let mut file = File::open(path)?;
    let length = file.metadata()?.len();
    let mut hasher = blake3::Hasher::new();
    for start in [0, length / 2, length.saturating_sub(SAMPLE)] {
        file.seek(SeekFrom::Start(start))?;
        hasher.update_reader((&mut file).take(SAMPLE))?;
    }
    Ok(hasher.finalize().as_bytes().to_vec())
}

/// The hash of everything in a file.
pub fn hash(path: &Path) -> std::io::Result<Vec<u8>> {
    let mut hasher = blake3::Hasher::new();
    hasher.update_reader(File::open(path)?)?;
    Ok(hasher.finalize().as_bytes().to_vec())
}

fn read_candidates(db: &Connection, sql: &str) -> Result<Vec<Candidate>> {
    let mut find = db.prepare(sql)?;
    let rows = find.query_map([], |row| {
        let (root, path): (String, String) = (row.get(2)?, row.get(3)?);
        Ok(Candidate { id: row.get(0)?, size: row.get(1)?, path: assets::join(&root, &path).into() })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Reads the candidates and stores what `work` makes of each in `column`.
fn fill(
    db: &mut Connection,
    column: &str,
    candidates: &[Candidate],
    work: fn(&Path) -> std::io::Result<Vec<u8>>,
    stop: &AtomicBool,
    on_progress: &mut dyn FnMut(usize),
) -> Result<()> {
    let pool = rayon::ThreadPoolBuilder::new().num_threads(THREADS).build();
    let Ok(pool) = pool else { return Ok(()) };
    let mut done = 0;
    for batch in candidates.chunks(BATCH) {
        if stop.load(Ordering::Relaxed) {
            break;
        }
        let made: Vec<_> = pool.install(|| batch.par_iter().map(|one| work(&one.path).ok()).collect());
        let step = db.transaction()?;
        for (one, made) in batch.iter().zip(made) {
            // One that cannot be read now gets another try after the next scan.
            step.prepare_cached(&format!("UPDATE files SET {column} = ?2 WHERE id = ?1"))?
                .execute(params![one.id, made])?;
        }
        step.commit()?;
        done += batch.len();
        on_progress(done);
    }
    Ok(())
}

const READABLE: &str = "NOT missing AND size > 0 AND content NOT IN ('cloud', 'unreadable')
    AND root_id IN (SELECT id FROM roots WHERE state = 'ready')";

/// Brings samples and hashes up to date, in all libraries.
pub fn compare(
    db: &mut Connection,
    stop: &AtomicBool,
    on_progress: &mut dyn FnMut(usize, usize),
) -> Result<()> {
    let open = |unknown: &str, same: &str| {
        format!(
            "SELECT files.id, files.size, roots.path, files.path FROM files JOIN roots ON roots.id = root_id
             WHERE {unknown} IS NULL AND {READABLE} AND {same}"
        )
    };
    let samples = read_candidates(
        db,
        &open(
            "sample",
            &format!("size IN (SELECT size FROM files WHERE {READABLE} GROUP BY size HAVING COUNT(*) > 1)"),
        ),
    )?;
    // How many of them have to be read whole is not known yet, so it counts files only.
    let count = samples.len();
    fill(db, "sample", &samples, sample, stop, &mut |done| on_progress(done, count))?;
    let mut whole = read_candidates(
        db,
        &open(
            "hash",
            &format!(
                "(size, sample) IN (SELECT size, sample FROM files WHERE {READABLE} AND sample IS NOT NULL
                  GROUP BY size, sample HAVING COUNT(*) > 1)"
            ),
        ),
    )?;
    whole.sort_by_key(|one| one.size);
    let count = whole.len();
    fill(db, "hash", &whole, hash, stop, &mut |done| on_progress(done, count))
}

/// Another asset with the same content.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Copy {
    pub id: i64,
    pub name: String,
    pub full_path: String,
}

/// Many materials share a black map or a white one. They are only copies if all of
/// their maps are.
const NOTHING_OF_ITS_OWN: &str = "NOT EXISTS (SELECT 1 FROM texture_maps t JOIN files m ON m.id = t.file_id
    WHERE t.asset_id = a.id AND m.hash IS NULL)";

/// SQL for "the main file of this asset is also somewhere else".
pub fn has_copies() -> String {
    format!(
        "a.file_id IN (SELECT f.id FROM files f WHERE f.hash IN (
             SELECT o.hash FROM assets a JOIN files o ON o.id = a.file_id
             WHERE o.hash IS NOT NULL AND NOT a.missing AND {NOTHING_OF_ITS_OWN}
             GROUP BY o.hash HAVING COUNT(*) > 1))
         AND {NOTHING_OF_ITS_OWN}"
    )
}

pub fn of_asset(db: &Connection, id: i64) -> Result<Vec<Copy>> {
    let mut find = db.prepare_cached(&format!(
        "SELECT b.id, b.name, roots.path, other.path
         FROM assets a JOIN files own ON own.id = a.file_id
         JOIN files other ON other.hash = own.hash AND other.id <> own.id
         JOIN assets b ON b.file_id = other.id JOIN roots ON roots.id = b.root_id
         WHERE a.id = ?1 AND NOT b.missing AND {NOTHING_OF_ITS_OWN} AND {}
         ORDER BY roots.path, other.path COLLATE NOCASE",
        NOTHING_OF_ITS_OWN.replace("a.id", "b.id")
    ))?;
    let rows = find.query_map([id], |row| {
        let (root, path): (String, String) = (row.get(2)?, row.get(3)?);
        Ok(Copy { id: row.get(0)?, name: row.get(1)?, full_path: assets::join(&root, &path) })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// How many files there are more than needed among some assets, and their size.
pub fn spare(db: &Connection, ids: &[i64]) -> Result<(i64, i64)> {
    let mut find = db.prepare_cached(
        "SELECT files.hash, assets.size FROM assets JOIN files ON files.id = file_id
         WHERE assets.id = ?1 AND hash IS NOT NULL",
    )?;
    let mut seen: HashMap<Vec<u8>, i64> = HashMap::new();
    let (mut count, mut size) = (0, 0);
    for id in ids {
        let row = find.query_row([id], |row| Ok((row.get(0)?, row.get(1)?))).optional()?;
        let Some((hash, own)): Option<(Vec<u8>, i64)> = row else { continue };
        let times = seen.entry(hash).or_default();
        if *times > 0 {
            count += 1;
            size += own;
        }
        *times += 1;
    }
    Ok((count, size))
}
