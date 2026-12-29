//! Conversions with a real Blender. Without one on this computer there is nothing to test.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::Mutex;

use asset_library_core::{database, libraries, scan};
use asset_library_integrations::import::{import, Library, Report};
use asset_library_integrations::{by_id, store, Options, BLENDER};
use rusqlite::Connection;

const CUBE: &str = "mtllib cube.mtl\nv 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\nvt 0 0\nvt 1 0\nvt 1 1\nvt 0 1\nusemtl Paint\nf 1/1 2/2 3/3 4/4\n";

fn blender() -> Option<PathBuf> {
    let found = by_id(BLENDER).unwrap().installations().into_iter().next();
    if found.is_none() {
        eprintln!("Blender is not installed, so this is not tested.");
    }
    found.map(|one| one.path)
}

/// Imports everything in a folder into a new project.
fn import_all(blender: PathBuf, files: &Path, program: &str, project: &Path) -> Report {
    let mut db = database::open_in_memory().unwrap();
    let library = libraries::create(&db, "Own").unwrap();
    let root = libraries::add_root(&db, library, files).unwrap();
    scan::scan(&mut db, root, false, &AtomicBool::new(false), &mut |_| {}).unwrap();
    let connection = store::connect(&db, program, project, None).unwrap();
    let ids: Vec<i64> = {
        let mut find = db.prepare("SELECT id FROM assets ORDER BY name").unwrap();
        find.query_map([], |row| row.get(0)).unwrap().map(Result::unwrap).collect()
    };
    let db: Mutex<Connection> = Mutex::new(db);
    let library =
        Library { db: &|| db.lock().unwrap(), dress: &|_| Vec::new(), picture: &|_| None, blender: Some(blender), unpacked: project.join("none") };
    import(&library, connection, &ids, &Options::default(), &AtomicBool::new(false), &|_, _, _| {}).unwrap()
}

fn library() -> tempfile::TempDir {
    let files = tempfile::tempdir().unwrap();
    std::fs::write(files.path().join("cube.obj"), CUBE).unwrap();
    std::fs::write(files.path().join("cube.mtl"), "newmtl Paint\nKd 1 0 0\n").unwrap();
    std::fs::write(files.path().join("broken.fbx"), "Kaydara FBX Binary  \0nothing").unwrap();
    files
}

#[test]
fn a_broken_file_does_not_stop_the_others() {
    let Some(blender) = blender() else { return };
    let (files, project) = (library(), tempfile::tempdir().unwrap());
    std::fs::write(project.path().join("project.ron"), "(name: \"One\")").unwrap();
    let report = import_all(blender, files.path(), "aRealEngine", project.path());
    assert_eq!((report.imported, report.files, report.failed.len()), (1, 1, 1), "{report:?}");
    assert!(report.failed[0].1.contains("Blender could not convert it"), "{report:?}");
    assert!(std::fs::read(project.path().join("models/cube.glb")).unwrap().starts_with(b"glTF"));
}

#[test]
fn an_asset_library_gets_blender_files() {
    let Some(blender) = blender() else { return };
    let (files, project) = (library(), tempfile::tempdir().unwrap());
    let report = import_all(blender, files.path(), BLENDER, project.path());
    assert_eq!(report.imported, 1, "{report:?}");
    let bytes = std::fs::read(project.path().join("cube.blend")).unwrap();
    // Packed, which starts like any zstd file.
    assert!(bytes.starts_with(b"\x28\xB5\x2F\xFD"));
}
