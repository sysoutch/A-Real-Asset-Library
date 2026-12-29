//! Whole imports into a project of A Real Engine.

use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::Mutex;

use image::{GrayImage, Luma, Rgb, RgbImage};
use quarry_core::{assets, database, libraries, scan};
use quarry_integrations::import::{check, import, Action, Checked, Report};
use quarry_integrations::store::{self, Status};
use quarry_integrations::{Existing, Options};
use rusqlite::Connection;
use serde_json::json;
use tempfile::TempDir;

struct World {
    db: Mutex<Connection>,
    files: TempDir,
    project: TempDir,
    root: i64,
    connection: i64,
}

fn write(folder: &Path, name: &str, bytes: impl AsRef<[u8]>) {
    let path = folder.join(name);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
}

impl World {
    /// `fill` puts files into the library.
    fn new(fill: impl Fn(&Path)) -> Self {
        let (files, project) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        fill(files.path());
        write(project.path(), "project.ron", "(name: \"Island \\\"One\\\"\", two_d: false)");
        let db = database::open_in_memory().unwrap();
        let library = libraries::create(&db, "Own").unwrap();
        let root = libraries::add_root(&db, library, files.path()).unwrap();
        let connection = store::connect(&db, "aRealEngine", project.path(), None).unwrap();
        let world = Self { db: Mutex::new(db), files, project, root, connection };
        world.scan();
        world
    }

    fn scan(&self) {
        scan::scan(&mut self.db.lock().unwrap(), self.root, false, &AtomicBool::new(false), &mut |_| {}).unwrap();
    }

    fn id(&self, name: &str) -> i64 {
        let db = self.db.lock().unwrap();
        db.query_row("SELECT id FROM assets WHERE name = ?1 AND NOT missing", [name], |row| row.get(0)).unwrap()
    }

    fn check(&self, name: &str, options: &Options) -> Checked {
        check(&|| self.db.lock().unwrap(), self.connection, &[self.id(name)], options).unwrap().pop().unwrap()
    }

    fn import(&self, name: &str, options: &Options) -> Report {
        let stop = AtomicBool::new(false);
        import(&|| self.db.lock().unwrap(), self.connection, &[self.id(name)], options, &stop, &|_, _| {}).unwrap()
    }

    fn status(&self, name: &str) -> Status {
        let id = self.id(name);
        let db = self.db.lock().unwrap();
        let connection = store::connection(&db, self.connection).unwrap();
        store::import_of(&db, &connection, id).unwrap().unwrap().status
    }

    fn text(&self, path: &str) -> String {
        std::fs::read_to_string(self.project.path().join(path)).unwrap()
    }

    /// The color of a pixel of a picture in the project.
    fn pixel(&self, path: &str) -> [u8; 4] {
        image::open(self.project.path().join(path)).unwrap().into_rgba8().get_pixel(1, 1).0
    }
}

fn gray(folder: &Path, name: &str, value: u8) {
    GrayImage::from_pixel(4, 4, Luma([value])).save(folder.join(name)).unwrap();
}

fn color(folder: &Path, name: &str, value: [u8; 3]) {
    RgbImage::from_pixel(4, 4, Rgb(value)).save(folder.join(name)).unwrap();
}

#[test]
fn a_material_is_made_of_its_maps() {
    let world = World::new(|folder| {
        color(folder, "Leaf_BaseColor.png", [10, 120, 30]);
        color(folder, "Leaf_NormalDX.png", [100, 50, 250]);
        gray(folder, "Leaf_Glossiness.png", 55);
        gray(folder, "Leaf_AO.png", 200);
        gray(folder, "Leaf_Opacity.png", 0);
        gray(folder, "Leaf_Height.png", 90);
    });
    let options = Options { folder: "Plants".into(), depth: 0.02, ..Options::default() };
    let checked = world.check("Leaf", &options);
    assert_eq!(checked.action, Action::Add);
    assert_eq!(checked.files.len(), 5);
    assert_eq!(world.import("Leaf", &options).files, 5);

    assert_eq!(world.pixel("images/Plants/Leaf.png"), [10, 120, 30, 0]);
    assert_eq!(world.pixel("images/Plants/Leaf_normal.png"), [100, 205, 250, 255]);
    assert_eq!(world.pixel("images/Plants/Leaf_surface.png"), [200, 200, 255, 255]);
    let text = world.text("materials/Plants/Leaf.material.ron");
    for line in [
        "params: (0, 1, 1, 1)",
        "texture: Some(\"images/Plants/Leaf.png\")",
        "normal_texture: Some(\"images/Plants/Leaf_normal.png\")",
        "surface_texture: Some(\"images/Plants/Leaf_surface.png\")",
        "height_texture: Some(\"images/Plants/Leaf_height.png\")",
        "extra: (0, 0.02, 0, 0)",
        "transparency: Cutout(0.5)",
    ] {
        assert!(text.contains(line), "{line} is not in {text}");
    }
    assert_eq!(world.status("Leaf"), Status::UpToDate);
    let db = world.db.lock().unwrap();
    let connection = store::connection(&db, world.connection).unwrap();
    assert_eq!(connection.name, "Island \"One\"");
    assert_eq!(connection.options.folder, "Plants");
    assert_eq!(store::history(&db, world.connection).unwrap()[0].what, "imported");
}

#[test]
fn an_import_notices_what_changed_since() {
    let world = World::new(|folder| color(folder, "poster.png", [1, 2, 3]));
    // Somebody else's file with the same name.
    write(world.project.path(), "images/poster.png", "mine");
    let options = Options::default();
    world.import("poster", &options);
    assert_eq!(world.text("images/poster.png"), "mine");
    assert_eq!(world.pixel("images/poster 2.png"), [1, 2, 3, 255]);
    assert_eq!(world.check("poster", &options).action, Action::Skip);

    color(world.files.path(), "poster.png", [90, 90, 90]);
    write(world.files.path(), "other.png", "");
    world.scan();
    assert_eq!(world.status("poster"), Status::Outdated);
    let checked = world.check("poster", &options);
    assert_eq!((checked.action, checked.files[0].replaces), (Action::Update, true));
    assert_eq!(world.import("poster", &options).updated, 1);
    assert_eq!(world.pixel("images/poster 2.png"), [90, 90, 90, 255]);

    write(world.project.path(), "images/poster 2.png", "painted over");
    assert_eq!(world.status("poster"), Status::ChangedThere);
    assert_eq!(world.import("poster", &options).skipped, 1);
    assert_eq!(world.text("images/poster 2.png"), "painted over");
    world.import("poster", &Options { existing: Existing::Copy, ..options.clone() });
    assert_eq!(world.text("images/poster 2.png"), "painted over");
    assert_eq!(world.pixel("images/poster 3.png"), [90, 90, 90, 255]);

    std::fs::remove_file(world.project.path().join("images/poster 3.png")).unwrap();
    assert_eq!(world.status("poster"), Status::Removed);
    assert_eq!(world.check("poster", &options).files[0].path, "images/poster 3.png");
}

#[test]
fn models_are_checked_and_packed() {
    let world = World::new(|folder| {
        let model = |extra: serde_json::Value| {
            let mut json = json!({ "asset": { "version": "2.0" }, "scenes": [{ "nodes": [] }], "scene": 0,
                "buffers": [{ "uri": "chair.bin", "byteLength": 4 }], "images": [{ "uri": "textures/wood.png" }] });
            json.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
            json.to_string()
        };
        write(folder, "chair.bin", [1, 2, 3, 4]);
        write(folder, "chair.gltf", model(json!({})));
        write(folder, "draco.gltf", model(json!({ "extensionsRequired": ["KHR_draco_mesh_compression"] })));
        write(folder, "empty.gltf", model(json!({ "scenes": [] })));
        // Not where the model says.
        write(folder, "elsewhere/wood.png", "");
        color(&folder.join("elsewhere"), "wood.png", [7, 7, 7]);
        write(folder, "ship.fbx", "; FBX 7.4.0 project file\n");
    });
    let options = Options::default();
    assert!(world.check("draco", &options).findings[0].text.contains("Draco"));
    assert_eq!(world.check("empty", &options).action, Action::Impossible);
    assert_eq!(world.check("ship", &options).action, Action::Impossible);
    let checked = world.check("chair", &options);
    assert_eq!(checked.findings.len(), 0, "{:?}", checked.findings);
    world.import("chair", &options);
    let bytes = std::fs::read(world.project.path().join("models/chair.glb")).unwrap();
    assert!(bytes.starts_with(b"glTF"));
    let failed = world.import("draco", &options).failed;
    assert_eq!(failed.len(), 1);
    assert_eq!(std::fs::read_dir(world.project.path().join("models")).unwrap().count(), 1);
}

#[test]
fn a_sky_becomes_a_picture() {
    let world = World::new(|folder| {
        let sky = image::Rgb32FImage::from_fn(64, 32, |x, _| Rgb([x as f32 / 8.0, 0.5, 0.2]));
        image::DynamicImage::ImageRgb32F(sky).save(folder.join("noon.hdr")).unwrap();
    });
    let checked = world.check("noon", &Options::default());
    assert_eq!(checked.files[0].path, "images/noon.jpg");
    world.import("noon", &Options { largest: Some(32), ..Options::default() });
    let made = image::open(world.project.path().join("images/noon.jpg")).unwrap();
    assert_eq!((made.width(), made.height()), (32, 16));
    let db = world.db.lock().unwrap();
    assert_eq!(assets::counts(&db, &Default::default()).unwrap().kinds.len(), 1);
}

#[test]
fn a_project_is_connected_once() {
    let world = World::new(|_| {});
    let db = world.db.lock().unwrap();
    assert!(store::connect(&db, "aRealEngine", world.project.path(), None).is_err());
    assert!(store::connect(&db, "aRealEngine", world.files.path(), None).is_err(), "no project.ron");
    store::disconnect(&db, world.connection).unwrap();
    assert!(store::connections(&db).unwrap().is_empty());
    assert!(world.project.path().join("project.ron").exists());
}
