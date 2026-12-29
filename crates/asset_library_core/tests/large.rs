//! How long it takes to forget much of a large library. Set LARGE_LIBRARY to a copy of
//! a database, never to the real one: `cargo test --release --test large -- --ignored`.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use asset_library_core::{database, libraries};
use rusqlite::Connection;

const LONGEST: Duration = Duration::from_secs(10);

/// Works on a copy of the copy, so that each test starts the same.
fn timed(what: &str, work: impl FnOnce(&mut Connection)) {
    let seed = PathBuf::from(std::env::var("LARGE_LIBRARY").unwrap());
    let own = tempfile::tempdir().unwrap();
    let file = own.path().join("library.db");
    std::fs::copy(seed, &file).unwrap();
    let start = Instant::now();
    let mut db = database::open(&file).unwrap();
    println!("opening for {what} took {:?}", start.elapsed());
    let start = Instant::now();
    work(&mut db);
    let took = start.elapsed();
    println!("{what} took {took:?}");
    assert!(took < LONGEST, "{what} took {took:?}");
}

fn first_root(db: &Connection) -> i64 {
    db.query_row("SELECT root_id FROM assets GROUP BY 1 ORDER BY SUM(missing) DESC", [], |row| row.get(0)).unwrap()
}

#[test]
#[ignore = "needs a large library"]
fn missing_assets_are_forgotten_quickly() {
    timed("forgetting", |db| {
        let root = first_root(db);
        println!("{} assets", libraries::forget_missing(db, root).unwrap());
    });
}

#[test]
#[ignore = "needs a large library"]
fn a_folder_is_removed_quickly() {
    timed("removing a folder", |db| {
        let root = first_root(db);
        libraries::remove_root(db, root).unwrap();
    });
}

#[test]
#[ignore = "needs a large library"]
fn a_library_is_removed_quickly() {
    timed("removing a library", |db| {
        let library = db.query_row("SELECT MAX(id) FROM libraries", [], |row| row.get(0)).unwrap();
        libraries::remove(db, library).unwrap();
    });
}
