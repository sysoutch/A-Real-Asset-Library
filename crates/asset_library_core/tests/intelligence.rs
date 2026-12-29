//! Materials out of textures, facts about models, copies and the filters for them.

mod place;

use std::fs;

use place::Place;
use asset_library_core::assets::{self, Filter, Sort};
use asset_library_core::maps::Map;
use asset_library_core::{libraries, materials};

#[test]
fn textures_with_the_same_name_become_one_material() {
    let mut place = Place::new();
    for map in ["BaseColor", "Normal", "Roughness", "AO"] {
        place.picture(&format!("bark/Bark_1_{map}.png"), 64, 64);
    }
    place.picture("oak/albedo.png", 32, 32);
    place.picture("oak/normal.png", 32, 32);
    place.picture("brick.png", 32, 32);
    place.picture("brick_nrm.png", 32, 32);
    // No materials: a sprite with its mask, letters, and a single map.
    place.picture("ui/hero_color.png", 8, 8);
    place.picture("ui/hero_alpha.png", 8, 8);
    for letter in ["b", "d", "n", "r"] {
        place.picture(&format!("letters/key_{letter}.png"), 8, 8);
    }
    place.picture("sand_normal.png", 8, 8);
    place.scan();
    let all = place.find(Filter { kind: Some(asset_library_core::formats::Kind::Material), ..Default::default() });
    assert_eq!(all, ["Bark_1", "brick", "oak"]);
    assert_eq!(place.find(Filter::default()).len(), 10);
    let bark = place.details("Bark_1");
    let maps: Vec<_> = bark.textures.iter().map(|one| one.map).collect();
    assert_eq!(maps, [Map::BaseColor, Map::Normal, Map::Roughness, Map::Occlusion]);
    assert!(bark.full_path.ends_with("Bark_1_BaseColor.png"));
    assert_eq!(bark.asset.file_count, 4);
    assert_eq!(place.search("bark"), ["Bark_1"]);
    // Nothing changes when nothing changed.
    place.scan();
    assert_eq!(place.details("Bark_1").asset.id, bark.asset.id);
}

#[test]
fn a_material_stays_itself_when_its_files_change() {
    let mut place = Place::new();
    place.picture("moss_normal.png", 8, 8);
    place.picture("moss_roughness.png", 8, 8);
    place.scan();
    let id = place.details("moss").asset.id;
    place.picture("moss_color.png", 16, 16);
    place.scan();
    let moss = place.details("moss");
    assert_eq!((moss.asset.id, moss.asset.width, moss.textures.len()), (id, Some(16), 3));
    // One map is gone: the material needs attention, but is still there.
    fs::remove_file(place.disk.path().join("moss_color.png")).unwrap();
    place.scan();
    let moss = place.details("moss");
    assert_eq!((moss.asset.id, moss.asset.missing, moss.asset.lost_refs), (id, false, 1));
    libraries::forget_missing(&mut place.db, place.root).unwrap();
    let moss = place.details("moss");
    assert_eq!((moss.asset.id, moss.asset.lost_refs, moss.textures.len()), (id, 0, 2));
}

#[test]
fn corrections_by_hand_survive_scans() {
    let mut place = Place::new();
    for name in ["wall_color", "wall_normal", "wall_rough", "extra", "odd"] {
        place.picture(&format!("{name}.png"), 8, 8);
    }
    place.scan();
    let wall = place.details("wall");
    let file = |details: &assets::Details, name: &str| {
        details.textures.iter().find(|one| one.path == format!("{name}.png")).unwrap().file_id
    };
    materials::set_map(&mut place.db, wall.asset.id, file(&wall, "wall_normal"), Some(Map::NormalDx)).unwrap();
    // The color leaves, and so another file has to stand for the material.
    materials::set_map(&mut place.db, wall.asset.id, file(&wall, "wall_color"), None).unwrap();
    let extra = place.details("extra").asset.id;
    let id = materials::combine(&mut place.db, &[wall.asset.id, extra], "New wall").unwrap();
    place.scan_everything();
    let new = place.details("New wall");
    assert_eq!(new.asset.id, id);
    let maps: Vec<_> = new.textures.iter().map(|one| (one.path.as_str(), one.map, one.by_hand)).collect();
    let expected = [
        ("extra.png", Map::BaseColor, true),
        ("wall_normal.png", Map::NormalDx, true),
        ("wall_rough.png", Map::Roughness, true),
    ];
    assert_eq!(maps, expected);
    assert_eq!(place.find(Filter::default()), ["New wall", "odd", "wall_color"]);

    materials::split(&mut place.db, &[id]).unwrap();
    place.scan_everything();
    assert_eq!(place.find(Filter::default()).len(), 5);
    let every: Vec<i64> = assets::ids(&place.db, &Filter::default(), Sort::Name, false).unwrap();
    materials::forget_choices(&mut place.db, &every).unwrap();
    assert_eq!(place.find(Filter::default()), ["extra", "odd", "wall"]);
    assert!(materials::combine(&mut place.db, &every, " ").is_err());
}

#[test]
fn textures_of_a_model_stay_with_it() {
    let mut place = Place::new();
    place.write("a/a.gltf", br#"{"images":[{"uri":"a_color.png"},{"uri":"a_normal.png"}]}"#);
    place.picture("a/a_color.png", 8, 8);
    place.picture("a/a_normal.png", 8, 8);
    place.picture("a/a_rough.png", 8, 8);
    place.scan();
    assert_eq!(place.find(Filter::default()), ["a", "a_rough"]);
}

#[test]
fn copies_are_found_in_all_libraries() {
    let mut place = Place::new();
    let long: Vec<u8> = (0..200_000u32).flat_map(u32::to_le_bytes).collect();
    let mut other = long.clone();
    // Not in any of the samples, so only the whole file tells.
    other[100_000] ^= 1;
    place.write("a.obj", &long);
    place.write("b/again.obj", &long);
    place.write("c.obj", &other);
    place.write("empty.obj", b"");
    place.write("empty2.obj", b"");
    place.scan();
    let copies = |place: &Place| place.find(Filter { copies: true, ..Default::default() });
    assert_eq!(copies(&place), ["a", "again"]);
    let total = |filter: Filter| assets::total(&place.db, &filter).unwrap();
    assert_eq!(total(Filter::default()), 5);
    assert_eq!(total(Filter { copies: true, ..Default::default() }), 2);
    assert_eq!(total(Filter { text: "again".into(), ..Default::default() }), 1);
    let a = place.details("a");
    assert_eq!(a.copies.len(), 1);
    assert!(a.copies[0].full_path.ends_with("again.obj"));
    let ids = assets::ids(&place.db, &Filter::default(), Sort::Copies, true).unwrap();
    assert_eq!(asset_library_core::copies::spare(&place.db, &ids).unwrap(), (1, 800_000));

    // Two materials with the same normal map are two materials.
    place.picture("m/a_normal.png", 8, 8);
    place.picture("m/b_normal.png", 8, 8);
    place.picture("m/a_rough.png", 16, 8);
    place.picture("m/b_rough.png", 32, 8);
    place.scan();
    assert_eq!(copies(&place), ["a", "again"]);

    place.write("b/again.obj", b"v 0 0 0");
    place.scan();
    assert!(copies(&place).is_empty());
}

#[test]
fn models_can_be_filtered_by_what_is_inside() {
    let mut place = Place::new();
    place.write("small.obj", b"v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n");
    place.write(
        "robot.gltf",
        br#"{"accessors":[{"count":30000}],"meshes":[{"primitives":[{"attributes":{"POSITION":0}}]}],
             "animations":[{},{}],"skins":[{"joints":[1,2]}],"extensionsRequired":["KHR_draco_mesh_compression"]}"#,
    );
    place.picture("wall_color.png", 64, 64);
    place.picture("wall_orm.png", 64, 64);
    place.picture("photo.png", 60, 64);
    place.scan();
    let of = |filter| place.find(filter);
    assert_eq!(of(Filter { triangles: Some((0, 999)), ..Default::default() }), ["small"]);
    assert_eq!(of(Filter { triangles: Some((10_000, 10_000)), ..Default::default() }), ["robot"]);
    assert_eq!(of(Filter { animated: true, rigged: true, ..Default::default() }), ["robot"]);
    assert_eq!(of(Filter { maps: vec![Map::Roughness, Map::BaseColor], ..Default::default() }), ["wall"]);
    assert!(of(Filter { maps: vec![Map::Height], ..Default::default() }).is_empty());
    assert_eq!(of(Filter { power_of_two: true, ..Default::default() }), ["wall"]);
    let robot = place.details("robot").model.unwrap();
    assert_eq!((robot.animations, robot.bones), (Some(2), Some(2)));
    assert_eq!(robot.required, ["KHR_draco_mesh_compression"]);
    let most = assets::ids(&place.db, &Filter::default(), Sort::Triangles, true).unwrap();
    assert_eq!(assets::some(&place.db, &most[..1]).unwrap()[0].name, "robot");
}

#[test]
fn a_model_finds_its_textures_and_nothing_outside() {
    use asset_library_core::locate::find;
    let mut place = Place::new();
    place.write("fox/models/fox.fbx", b"");
    place.picture("fox/textures/fur.png", 8, 8);
    place.picture("bear/textures/fur.png", 8, 8);
    place.picture("fox/textures/eye.tga", 8, 8);
    place.scan();
    let path = |wanted: &str| {
        let source = find(&place.db, place.root, wanted).ok()?;
        let path = source.path.strip_prefix(place.disk.path()).unwrap().to_string_lossy().replace('\\', "/");
        Some(path)
    };
    assert_eq!(path("fox/models/../textures/FUR.png").as_deref(), Some("fox/textures/fur.png"));
    // Where it was on another computer.
    assert_eq!(path("fox/models/C:/work/fur.png").as_deref(), Some("fox/textures/fur.png"));
    assert_eq!(path("bear/fur.png").as_deref(), Some("bear/textures/fur.png"));
    // Saved in another format since.
    assert_eq!(path("fox/models/eye.psd").as_deref(), Some("fox/textures/eye.tga"));
    assert_eq!(path("../../secret.png"), None);
    assert_eq!(path("fox/models/e_e.psd"), None);
}

#[test]
fn what_the_viewer_measured_fills_gaps_and_stays() {
    use asset_library_core::measured::{store, Measured};
    use asset_library_core::thumbs::{drawn, keep_drawn, Drawn};
    let mut place = Place::new();
    place.write("a.dae", b"<COLLADA/>");
    place.scan();
    let id = place.details("a").asset.id;
    let source = assets::source(&place.db, id).unwrap();
    let found = Measured { triangles: Some(12), size: Some([1.0, 2.0, 3.0]), in_meters: true, ..Default::default() };
    store(&place.db, &source, &found).unwrap();
    place.scan_everything();
    let model = place.details("a").model.unwrap();
    assert_eq!((model.triangles, model.size, model.in_meters), (Some(12), Some([1.0, 2.0, 3.0]), true));

    let cache = tempfile::tempdir().unwrap();
    assert_eq!(drawn(cache.path(), &source), Drawn::NotYet);
    assert!(keep_drawn(cache.path(), &source, b"text").is_err());
    keep_drawn(cache.path(), &source, b"").unwrap();
    assert_eq!(drawn(cache.path(), &source), Drawn::Failed);
    keep_drawn(cache.path(), &source, b"\x89PNG\r\n\x1a\n").unwrap();
    assert_eq!(asset_library_core::thumbs::get(cache.path(), &source, 320).unwrap().mime, "image/png");
    keep_drawn(cache.path(), &source, b"RIFF\0\0\0\0WEBPVP8 ").unwrap();
    assert_eq!(drawn(cache.path(), &source), Drawn::There);
}
