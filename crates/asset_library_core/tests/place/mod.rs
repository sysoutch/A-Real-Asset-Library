//! A folder on disk with a library for it. Not every test needs all of it.
#![allow(dead_code)]

use std::fs;
use std::sync::atomic::AtomicBool;

use asset_library_core::assets::{self, Filter, Sort};
use asset_library_core::scan::{scan, Summary};
use asset_library_core::{database, libraries};
use rusqlite::Connection;
use tempfile::TempDir;

pub struct Place {
    pub disk: TempDir,
    pub db: Connection,
    pub library: i64,
    pub root: i64,
}

impl Place {
    pub fn new() -> Self {
        let disk = tempfile::tempdir().unwrap();
        let db = database::open_in_memory().unwrap();
        let library = libraries::create(&db, "Test").unwrap();
        let root = libraries::add_root(&db, library, disk.path()).unwrap();
        Self { disk, db, library, root }
    }

    pub fn write(&self, path: &str, bytes: &[u8]) {
        let full = self.disk.path().join(path);
        fs::create_dir_all(full.parent().unwrap()).unwrap();
        fs::write(full, bytes).unwrap();
    }

    pub fn picture(&self, path: &str, width: u32, height: u32) {
        let full = self.disk.path().join(path);
        fs::create_dir_all(full.parent().unwrap()).unwrap();
        image::RgbImage::from_pixel(width, height, image::Rgb([200, 80, 40])).save(full).unwrap();
    }

    pub fn scan(&mut self) -> Summary {
        scan(&mut self.db, self.root, false, &AtomicBool::new(false), &mut |_| {}).unwrap()
    }

    pub fn scan_everything(&mut self) -> Summary {
        scan(&mut self.db, self.root, true, &AtomicBool::new(false), &mut |_| {}).unwrap()
    }

    pub fn find(&self, filter: Filter) -> Vec<String> {
        let ids = assets::ids(&self.db, &filter, Sort::Name, false).unwrap();
        let some = assets::some(&self.db, &ids).unwrap();
        some.into_iter().map(|asset| asset.name).collect()
    }

    pub fn search(&self, text: &str) -> Vec<String> {
        self.find(Filter { text: text.into(), ..Default::default() })
    }

    pub fn details(&self, name: &str) -> assets::Details {
        let ids = assets::ids(&self.db, &Filter::default(), Sort::Name, false).unwrap();
        let some = assets::some(&self.db, &ids).unwrap();
        let id = some.iter().find(|asset| asset.name == name).expect(name).id;
        assets::details(&self.db, id).unwrap()
    }
}
