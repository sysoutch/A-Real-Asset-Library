//! What the user adds to assets, and that it stays when files change.

mod place;

use std::fs;

use place::Place;
use asset_library_core::assets::{self, Filter};
use asset_library_core::{collections, export, marks, materials};

fn id(place: &Place, name: &str) -> i64 {
    place.details(name).asset.id
}

fn tag_names(place: &Place, name: &str) -> Vec<String> {
    let marks = marks::of(&place.db, &[id(place, name)]).unwrap();
    marks.tags.into_iter().map(|tag| tag.name).collect()
}

fn small() -> Place {
    let mut place = Place::new();
    place.picture("wood/oak.png", 8, 8);
    place.picture("wood/pine.png", 16, 8);
    place.picture("stone/slate.png", 32, 8);
    place.scan();
    place
}

#[test]
fn tags_of_many_assets() {
    let mut place = small();
    let (oak, pine, slate) = (id(&place, "oak"), id(&place, "pine"), id(&place, "slate"));
    marks::add_tags(&mut place.db, &[oak, pine], "Warm,  indoor  floor , warm").unwrap();
    marks::add_tags(&mut place.db, &[slate], "cold").unwrap();
    assert_eq!(tag_names(&place, "oak"), ["indoor floor", "Warm"]);

    let both = marks::of(&place.db, &[oak, slate]).unwrap();
    let counts: Vec<_> = both.tags.iter().map(|tag| (tag.name.as_str(), tag.count)).collect();
    assert_eq!(counts, [("cold", 1), ("indoor floor", 1), ("Warm", 1)]);

    let warm = both.tags[2].id;
    assert_eq!(place.find(Filter { tags: vec![warm], ..Default::default() }), ["oak", "pine"]);
    assert_eq!(place.search("indoor"), ["oak", "pine"]);
    assert_eq!(place.search("wood flo"), ["oak", "pine"]);
    let view = assets::counts(&place.db, &Filter { tags: vec![warm], ..Default::default() }).unwrap();
    assert_eq!(view.tags.len(), 2);

    // Renamed to one that exists, both become one.
    marks::rename_tag(&mut place.db, warm, "COLD").unwrap();
    assert_eq!(tag_names(&place, "oak"), ["cold", "indoor floor"]);
    assert_eq!(marks::tags(&place.db).unwrap().len(), 2);

    // Without assets a tag is gone.
    let floor = marks::tags(&place.db).unwrap()[1].id;
    marks::remove_tag(&mut place.db, &[oak, pine], floor).unwrap();
    assert_eq!(marks::tags(&place.db).unwrap().len(), 1);
    assert_eq!(place.find(Filter { untagged: true, ..Default::default() }).len(), 0);
    assert!(marks::add_tags(&mut place.db, &[oak], " , ").is_err());
}

#[test]
fn favorites_and_notes() {
    let place = small();
    let (oak, pine) = (id(&place, "oak"), id(&place, "pine"));
    marks::set_favorite(&place.db, &[oak, pine], true).unwrap();
    marks::set_favorite(&place.db, &[oak, pine], true).unwrap();
    marks::set_favorite(&place.db, &[pine], false).unwrap();
    assert_eq!(place.find(Filter { favorites: true, ..Default::default() }), ["oak"]);
    assert!(place.details("oak").asset.favorite);
    marks::set_note(&place.db, oak, "  Used for the 100% real table ").unwrap();
    assert_eq!(marks::of(&place.db, &[oak]).unwrap().note, "Used for the 100% real table");
    assert_eq!(place.search("table"), ["oak"]);
    assert_eq!(place.search("100%"), ["oak"]);
    assert_eq!(place.find(Filter { noted: true, ..Default::default() }), ["oak"]);
    marks::set_note(&place.db, oak, " ").unwrap();
    assert!(place.search("table").is_empty());
    assert!(marks::set_note(&place.db, 9999, "x").is_err());
}

#[test]
fn a_turned_model_has_a_picture_of_its_own() {
    use asset_library_core::assets::source;
    use asset_library_core::thumbs::{drawn, keep_drawn, Drawn};
    const PICTURE: &[u8] = b"RIFF\0\0\0\0WEBPVP8 ";
    let mut place = Place::new();
    place.write("chest.stl", b"solid chest");
    place.scan();
    let chest = id(&place, "chest");
    let cache = tempfile::tempdir().unwrap();
    let state = |place: &Place| drawn(cache.path(), &source(&place.db, chest).unwrap());
    keep_drawn(cache.path(), &source(&place.db, chest).unwrap(), PICTURE).unwrap();
    marks::set_turned(&place.db, chest, true).unwrap();
    marks::set_turned(&place.db, chest, true).unwrap();
    assert!(place.details("chest").asset.turned);
    assert_eq!(state(&place), Drawn::NotYet);
    place.scan();
    assert!(place.details("chest").asset.turned, "a scan forgot it");
    marks::set_turned(&place.db, chest, false).unwrap();
    assert!(!place.details("chest").asset.turned);
    assert_eq!(state(&place), Drawn::There);
    assert_eq!(fs::read(place.disk.path().join("chest.stl")).unwrap(), b"solid chest");
}

#[test]
fn collections_inside_of_each_other() {
    let place = small();
    let db = &place.db;
    let (oak, slate) = (id(&place, "oak"), id(&place, "slate"));
    let game = collections::create(db, "Game", None, true).unwrap();
    let level = collections::create(db, "Level 1", Some(game), false).unwrap();
    let props = collections::create(db, "Props", Some(level), false).unwrap();
    assert_eq!(collections::add(db, level, &[oak]).unwrap(), 1);
    assert_eq!(collections::add(db, props, &[oak, slate]).unwrap(), 2);
    assert_eq!(collections::add(db, props, &[oak, 9999]).unwrap(), 0);
    let count = |id| collections::all(db).unwrap().into_iter().find(|one| one.id == id).unwrap().assets;
    assert_eq!((count(game), count(level), count(props)), (2, 2, 2));
    let inside = |id| place.find(Filter { collection_id: Some(id), ..Default::default() });
    assert_eq!(inside(game), ["oak", "slate"]);

    assert!(collections::move_to(db, level, Some(props)).is_err(), "into itself");
    assert!(collections::move_to(db, game, Some(props)).is_err(), "a project stays at the top");
    assert!(collections::create(db, "level 1", Some(game), false).is_err(), "the name is taken");
    assert!(collections::create(db, "Inner", Some(game), true).is_err());
    collections::move_to(db, props, None).unwrap();
    assert_eq!(inside(game), ["oak"]);
    collections::move_to(db, props, Some(game)).unwrap();

    collections::take_out(db, game, &[oak], false).unwrap();
    assert_eq!(inside(game), ["oak", "slate"], "it is only further inside");
    collections::take_out(db, game, &[oak], true).unwrap();
    assert_eq!(inside(game), ["slate"]);
    collections::remove(db, game).unwrap();
    assert!(collections::all(db).unwrap().is_empty());
    assert_eq!(place.find(Filter::default()).len(), 3);
}

#[test]
fn a_moved_file_keeps_what_the_user_said() {
    let mut place = small();
    let oak = id(&place, "oak");
    marks::add_tags(&mut place.db, &[oak], "warm").unwrap();
    let disk = place.disk.path().to_path_buf();
    fs::rename(disk.join("wood"), disk.join("timber")).unwrap();
    let summary = place.scan();
    assert_eq!((summary.added, summary.missing), (0, 0));
    let moved = place.details("oak");
    assert_eq!((moved.asset.id, moved.asset.folder.as_str()), (oak, "timber"));
    assert_eq!(place.search("timber").len(), 2);
    assert!(place.search("wood").is_empty());

    // Another name, too.
    fs::rename(disk.join("timber/oak.png"), disk.join("beech.png")).unwrap();
    place.scan();
    assert_eq!(id(&place, "beech"), oak);
    assert_eq!(tag_names(&place, "beech"), ["warm"]);

    // A copy is a new asset, and the first one stays.
    fs::copy(disk.join("beech.png"), disk.join("copy.png")).unwrap();
    assert_eq!(place.scan().added, 1);
    assert!(tag_names(&place, "copy").is_empty());
    assert_eq!(tag_names(&place, "beech"), ["warm"]);
}

#[test]
fn a_material_takes_over_from_its_textures() {
    let mut place = small();
    let ids = [id(&place, "oak"), id(&place, "pine")];
    marks::add_tags(&mut place.db, &ids[1..], "warm").unwrap();
    marks::set_favorite(&place.db, &ids[1..], true).unwrap();
    marks::set_note(&place.db, ids[0], "first").unwrap();
    marks::set_note(&place.db, ids[1], "second").unwrap();
    let floor = collections::create(&place.db, "Floors", None, false).unwrap();
    collections::add(&place.db, floor, &ids).unwrap();
    let material = materials::combine(&mut place.db, &ids, "Planks").unwrap();
    let marks = marks::of(&place.db, &[material]).unwrap();
    assert_eq!((marks.favorites, marks.tags.len(), marks.collections.len()), (1, 1, 1));
    assert!(marks.note.contains("first") && marks.note.contains("second"), "{}", marks.note);
}

#[test]
fn an_export_has_all_files_and_never_replaces() {
    let mut place = Place::new();
    place.write("pack/chair/chair.gltf", br#"{"buffers":[{"uri":"data/chair.bin"}],"images":[{"uri":"../tex/red.png"}]}"#);
    place.write("pack/chair/data/chair.bin", &[1; 10]);
    place.picture("pack/tex/red.png", 8, 8);
    place.picture("pack/tex/other.png", 8, 8);
    place.picture("gone.png", 8, 8);
    place.scan();
    fs::remove_file(place.disk.path().join("gone.png")).unwrap();
    place.scan();
    let target = tempfile::tempdir().unwrap();
    let ids = [id(&place, "chair"), id(&place, "gone")];
    let plan = export::plan(&place.db, &ids).unwrap();
    assert_eq!((plan.items.len(), plan.missing.len()), (3, 1));
    for expected in ["My: set", "My- set 2"] {
        let done = export::run(&plan, target.path(), "My: set", &mut |_, _| true).unwrap().unwrap();
        assert_eq!(done.folder, target.path().join(expected.replace(':', "-")));
        assert!(done.folder.join("chair/chair.gltf").is_file());
        assert!(done.folder.join("chair/data/chair.bin").is_file());
        assert!(done.folder.join("tex/red.png").is_file());
        assert!(!done.folder.join("tex/other.png").exists());
    }
    // Stopped in the middle, nothing stays behind.
    let mut asked = 0;
    let stopped = export::run(&plan, target.path(), "Third", &mut |_, _| {
        asked += 1;
        asked < 3
    });
    assert!(stopped.unwrap().is_none());
    assert!(!target.path().join("Third").exists());
    assert!(export::run(&plan, &target.path().join("nowhere"), "x", &mut |_, _| true).is_err());
}
