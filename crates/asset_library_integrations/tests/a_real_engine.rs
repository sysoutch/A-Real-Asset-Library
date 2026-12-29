//! Whole imports into a project of A Real Engine.

mod common;

use std::path::Path;

use common::{color, gray, write, World};
use asset_library_core::assets;
use asset_library_integrations::import::Action;
use asset_library_integrations::store::{self, Status};
use asset_library_integrations::{Existing, Options};
use serde_json::json;

fn world(fill: impl Fn(&Path)) -> World {
    let project = "(name: \"Island \\\"One\\\"\", two_d: false)";
    World::new("aRealEngine", |folder| write(folder, "project.ron", project), fill)
}

#[test]
fn a_material_is_made_of_its_maps() {
    let world = world(|folder| {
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
    let world = world(|folder| color(folder, "poster.png", [1, 2, 3]));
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
    let world = world(|folder| {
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
    let world = world(|folder| {
        let sky = image::Rgb32FImage::from_fn(64, 32, |x, _| image::Rgb([x as f32 / 8.0, 0.5, 0.2]));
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
    let world = world(|_| {});
    let db = world.db.lock().unwrap();
    assert!(store::connect(&db, "aRealEngine", world.project.path(), None).is_err());
    assert!(store::connect(&db, "aRealEngine", world.files.path(), None).is_err(), "no project.ron");
    store::disconnect(&db, world.connection).unwrap();
    assert!(store::connections(&db).unwrap().is_empty());
    assert!(world.project.path().join("project.ron").exists());
}
