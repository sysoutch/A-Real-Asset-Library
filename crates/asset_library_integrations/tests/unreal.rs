//! Imports with a real Unreal. Without one on this computer, only the refusals are tested.

mod common;

use std::path::Path;

use common::{color, gray, write, World};
use asset_library_integrations::store::Status;
use asset_library_integrations::{by_id, Existing, Options};

const TRIANGLE: &str = "v 0 0 0\nv 1 0 0\nv 0 1 0\nvt 0 0\nvt 1 0\nvt 0 1\nvn 0 0 1\nf 1/1/1 2/2/1 3/3/1\n";
/// Finished by hand, or by Unreal itself: an asset starts with these.
const ASSET: [u8; 4] = [0xC1, 0x83, 0x2A, 0x9E];

fn world(version: &str) -> World {
    let prepare = |folder: &Path| {
        let settings = format!("{{ \"FileVersion\": 3, \"EngineAssociation\": \"{version}\" }}");
        write(folder, "Meadow.uproject", settings);
    };
    World::new("unreal", prepare, |folder| {
        color(folder, "Red Brick_BaseColor.png", [180, 60, 40]);
        color(folder, "Red Brick_NormalGL.png", [128, 128, 255]);
        gray(folder, "Red Brick_Roughness.png", 90);
        write(folder, "sail.obj", TRIANGLE);
    })
}

/// The files of a folder in the project, by their names.
fn files(world: &World, folder: &str) -> Vec<String> {
    let entries = std::fs::read_dir(world.project.path().join(folder)).unwrap();
    let mut names: Vec<String> = entries.map(|entry| entry.unwrap().file_name().into_string().unwrap()).collect();
    names.sort();
    names
}

#[test]
fn a_project_of_a_version_that_is_not_here_is_refused() {
    let world = world("4.1");
    let checked = world.check("sail", &Options::default());
    assert!(checked.findings[0].text.contains("Unreal 4.1"), "{:?}", checked.findings);
}

#[test]
fn unreal_makes_the_assets_in_a_project_of_its_own() {
    let Some(newest) = by_id("unreal").unwrap().installations().into_iter().next() else {
        eprintln!("Unreal is not installed, so this is not tested.");
        return;
    };
    let version: Vec<&str> = newest.version.split('.').take(2).collect();
    let world = world(&version.join("."));
    let report = world.import("Red Brick", &Options::default());
    assert_eq!((report.imported, report.files), (1, 4), "{report:?}");
    let folder = "Content/AssetLibrary/Red_Brick";
    let made = ["M_Red_Brick", "T_Red_Brick_Color", "T_Red_Brick_Normal", "T_Red_Brick_ORM"].map(|name| format!("{name}.uasset"));
    assert_eq!(files(&world, folder), made);
    let path = world.project.path().join(folder).join(&made[0]);
    assert!(std::fs::read(&path).unwrap().starts_with(&ASSET));
    // Nothing of the empty project stays behind.
    assert_eq!(files(&world, ""), ["Content", "Meadow.uproject"]);

    // What the user changed is noticed, and a copy leaves it alone.
    std::fs::write(&path, "mine").unwrap();
    assert_eq!(world.status("Red Brick"), Status::ChangedThere);
    let copy = Options { existing: Existing::Copy, ..Options::default() };
    let checked = world.check("Red Brick", &copy);
    assert!(checked.files.iter().all(|file| !file.replaces && file.path != format!("{folder}/")), "{:?}", checked.files);
}
