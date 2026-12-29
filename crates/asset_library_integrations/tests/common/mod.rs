//! A library with files, and a project to import them into.
#![allow(dead_code, reason = "each test uses a part of it")]

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::Mutex;

use image::{GrayImage, Luma, Rgb, RgbImage};
use asset_library_core::{database, libraries, scan};
use asset_library_integrations::import::{check, import, Checked, Library, Report};
use asset_library_integrations::store::{self, Status};
use asset_library_integrations::Options;
use rusqlite::Connection;
use tempfile::TempDir;

pub struct World {
    pub db: Mutex<Connection>,
    pub files: TempDir,
    pub project: TempDir,
    root: i64,
    pub connection: i64,
    pub blender: Option<PathBuf>,
}

pub fn write(folder: &Path, name: &str, bytes: impl AsRef<[u8]>) {
    let path = folder.join(name);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
}

impl World {
    /// `fill` puts files into the library, and `prepare` makes a project of the program.
    pub fn new(program: &str, prepare: impl Fn(&Path), fill: impl Fn(&Path)) -> Self {
        let (files, project) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        fill(files.path());
        prepare(project.path());
        let db = database::open_in_memory().unwrap();
        let library = libraries::create(&db, "Own").unwrap();
        let root = libraries::add_root(&db, library, files.path()).unwrap();
        let connection = store::connect(&db, program, project.path(), None).unwrap();
        let world = Self { db: Mutex::new(db), files, project, root, connection, blender: None };
        world.scan();
        world
    }

    /// What imports get to know. Its functions stay for as long as the test runs.
    pub fn library(&self) -> Library<'_> {
        Library {
            db: Box::leak(Box::new(|| self.db.lock().unwrap())),
            dress: &|_| Vec::new(),
            picture: &|_| None,
            blender: self.blender.clone(),
            unpacked: self.project.path().join("unpacked"),
        }
    }

    pub fn scan(&self) {
        scan::scan(&mut self.db.lock().unwrap(), self.root, false, &AtomicBool::new(false), &mut |_| {}).unwrap();
    }

    pub fn id(&self, name: &str) -> i64 {
        let db = self.db.lock().unwrap();
        db.query_row("SELECT id FROM assets WHERE name = ?1 AND NOT missing", [name], |row| row.get(0)).unwrap()
    }

    pub fn check(&self, name: &str, options: &Options) -> Checked {
        check(&self.library(), self.connection, &[self.id(name)], options).unwrap().pop().unwrap()
    }

    pub fn import(&self, name: &str, options: &Options) -> Report {
        let stop = AtomicBool::new(false);
        import(&self.library(), self.connection, &[self.id(name)], options, &stop, &|_, _, _| {}).unwrap()
    }

    pub fn status(&self, name: &str) -> Status {
        let id = self.id(name);
        let db = self.db.lock().unwrap();
        let connection = store::connection(&db, self.connection).unwrap();
        store::import_of(&db, &connection, id).unwrap().unwrap().status
    }

    pub fn text(&self, path: &str) -> String {
        std::fs::read_to_string(self.project.path().join(path)).unwrap()
    }

    /// The color of a pixel of a picture in the project.
    pub fn pixel(&self, path: &str) -> [u8; 4] {
        image::open(self.project.path().join(path)).unwrap().into_rgba8().get_pixel(1, 1).0
    }
}

pub fn gray(folder: &Path, name: &str, value: u8) {
    GrayImage::from_pixel(4, 4, Luma([value])).save(folder.join(name)).unwrap();
}

pub fn color(folder: &Path, name: &str, value: [u8; 3]) {
    RgbImage::from_pixel(4, 4, Rgb(value)).save(folder.join(name)).unwrap();
}
