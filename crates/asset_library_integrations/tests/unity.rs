//! Whole imports into a project of Unity. What Unity makes of them is not tested here.

mod common;

use std::path::Path;

use common::{color, gray, write, World};
use asset_library_integrations::Options;
use serde_json::{json, Value};

const SCRIPT: &str = "Assets/AssetLibrary/Editor/AssetLibraryImporter.cs";

fn world(fill: impl Fn(&Path)) -> World {
    let prepare = |folder: &Path| {
        write(folder, "ProjectSettings/ProjectVersion.txt", "m_EditorVersion: 6000.3.23f1\n");
        std::fs::create_dir(folder.join("Assets")).unwrap();
    };
    World::new("unity", prepare, fill)
}

fn read(world: &World, path: &str) -> Value {
    serde_json::from_str(&world.text(path)).unwrap()
}

#[test]
fn a_material_gets_a_mask_and_a_description() {
    let world = world(|folder| {
        color(folder, "Leaf_BaseColor.png", [10, 120, 30]);
        color(folder, "Leaf_NormalDX.png", [100, 50, 250]);
        gray(folder, "Leaf_Roughness.png", 55);
        gray(folder, "Leaf_AO.png", 200);
    });
    let options = Options { folder: "Plants".into(), ..Options::default() };
    assert_eq!(world.import("Leaf", &options).files, 4);
    assert_eq!(world.pixel("Assets/Textures/Plants/Leaf_normal.png"), [100, 205, 250, 255]);
    assert_eq!(world.pixel("Assets/Textures/Plants/Leaf_mask.png"), [0, 200, 255, 200]);
    let described = &read(&world, "Assets/Materials/Plants/Leaf.assetlibrary.json")["materials"][0];
    assert_eq!(described["mask"], "Assets/Textures/Plants/Leaf_mask.png");
    assert_eq!(described["cutoff"], -1.0);

    // A change of the user stays, until there is a newer version.
    let changed = world.text(SCRIPT) + "// mine";
    write(world.project.path(), SCRIPT, &changed);
    assert!(world.check("Leaf", &options).findings.is_empty());
    let again = Options { existing: asset_library_integrations::Existing::Replace, ..options };
    assert_eq!(world.import("Leaf", &again).updated, 1);
    assert_eq!(world.text(SCRIPT), changed);
}

/// One triangle, with a picture inside.
fn model(picture: &[u8]) -> Vec<u8> {
    use base64::{engine::general_purpose::STANDARD, Engine};
    let numbers: Vec<u8> = [0f32, 0., 0., 1., 0., 0., 0., 1., 0.].iter().flat_map(|number| number.to_le_bytes()).collect();
    let json = json!({
        "asset": { "version": "2.0" },
        "scenes": [{ "nodes": [0] }], "nodes": [{ "mesh": 0 }],
        "meshes": [{ "primitives": [{ "attributes": { "POSITION": 0, "COLOR_0": 0 }, "material": 0 }] }],
        "accessors": [{ "bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3", "min": [0, 0, 0], "max": [1, 1, 0] }],
        "bufferViews": [{ "buffer": 0, "byteLength": 36 }],
        "buffers": [{ "byteLength": 36, "uri": format!("data:application/octet-stream;base64,{}", STANDARD.encode(numbers)) }],
        "images": [{ "uri": format!("data:image/png;base64,{}", STANDARD.encode(picture)) }],
        "textures": [{ "source": 0 }],
        "materials": [{ "name": "Bark", "alphaMode": "MASK", "pbrMetallicRoughness": {
            "metallicRoughnessTexture": { "index": 0 }, "baseColorFactor": [0.5, 1, 1, 1] } }]
    });
    json.to_string().into_bytes()
}

#[test]
fn materials_inside_of_a_model_come_along() {
    let mut world = world(|folder| {
        color(folder, "picture.png", [9, 100, 255]);
        let picture = std::fs::read(folder.join("picture.png")).unwrap();
        write(folder, "tree.gltf", model(&picture));
    });
    let options = Options::default();
    assert!(world.check("tree", &options).findings[0].text.contains("With Blender"));
    world.blender = asset_library_integrations::by_id("blender").unwrap().installations().into_iter().next().map(|one| one.path);
    if world.blender.is_none() {
        return;
    }
    let report = world.import("tree", &options);
    assert_eq!((report.imported, report.files), (1, 3), "{report:?}");
    assert_eq!(world.pixel("Assets/Textures/tree_Bark_mask.png"), [255, 255, 255, 155]);
    let all = read(&world, "Assets/Materials/tree/tree.assetlibrary.json");
    assert_eq!(all["model"], "Assets/Models/tree.fbx");
    let bark = &all["materials"][0];
    // The shape says that its points have colors.
    assert_eq!(bark["painted"], true);
    assert_eq!((&bark["name"], &bark["cutoff"], &bark["tint"][0]), (&json!("Bark"), &json!(0.5), &json!(0.5)));
}
