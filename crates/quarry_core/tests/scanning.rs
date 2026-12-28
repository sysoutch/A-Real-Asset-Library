//! Whole scans of real folders with real files.

use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use quarry_core::assets::{self, Filter, Sort};
use quarry_core::formats::Kind;
use quarry_core::scan::{scan, Outcome, Summary};
use quarry_core::{database, libraries, thumbs};
use rusqlite::Connection;
use tempfile::TempDir;

struct Place {
    disk: TempDir,
    db: Connection,
    library: i64,
    root: i64,
}

impl Place {
    fn new() -> Self {
        let disk = tempfile::tempdir().unwrap();
        let db = database::open_in_memory().unwrap();
        let library = libraries::create(&db, "Test").unwrap();
        let root = libraries::add_root(&db, library, disk.path()).unwrap();
        Self { disk, db, library, root }
    }

    fn write(&self, path: &str, bytes: &[u8]) {
        let full = self.disk.path().join(path);
        fs::create_dir_all(full.parent().unwrap()).unwrap();
        fs::write(full, bytes).unwrap();
    }

    fn picture(&self, path: &str, width: u32, height: u32) {
        let full = self.disk.path().join(path);
        fs::create_dir_all(full.parent().unwrap()).unwrap();
        image::RgbImage::from_pixel(width, height, image::Rgb([200, 80, 40])).save(full).unwrap();
    }

    fn scan(&mut self) -> Summary {
        scan(&mut self.db, self.root, false, &AtomicBool::new(false), &mut |_| {}).unwrap()
    }

    fn find(&self, filter: Filter) -> Vec<String> {
        let ids = assets::ids(&self.db, &filter, Sort::Name, false).unwrap();
        let some = assets::some(&self.db, &ids).unwrap();
        some.into_iter().map(|asset| asset.name).collect()
    }

    fn search(&self, text: &str) -> Vec<String> {
        self.find(Filter { text: text.into(), ..Default::default() })
    }

    fn details(&self, name: &str) -> assets::Details {
        let ids = assets::ids(&self.db, &Filter::default(), Sort::Name, false).unwrap();
        let some = assets::some(&self.db, &ids).unwrap();
        let id = some.iter().find(|asset| asset.name == name).expect(name).id;
        assets::details(&self.db, id).unwrap()
    }
}

#[test]
fn a_second_scan_reads_nothing_again() {
    let mut place = Place::new();
    place.picture("wood/oak.png", 64, 32);
    place.write("notes.txt", b"not an asset");
    place.picture(".cache/hidden.png", 8, 8);
    place.picture("node_modules/logo.png", 8, 8);
    let first = place.scan();
    assert_eq!((first.added, first.unchanged), (1, 0));
    let oak = place.details("oak");
    assert_eq!((oak.asset.width, oak.asset.height), (Some(64), Some(32)));
    assert_eq!(oak.asset.folder, "wood");

    let second = place.scan();
    assert_eq!((second.added, second.changed, second.unchanged), (0, 0, 1));

    place.picture("wood/oak.png", 128, 128);
    assert_eq!(place.scan().changed, 1);
    let bigger = place.details("oak");
    assert_eq!(bigger.asset.width, Some(128));
    assert_eq!(bigger.asset.id, oak.asset.id);
}

#[test]
fn a_model_has_the_files_that_it_names() {
    let mut place = Place::new();
    place.write(
        "chair/chair.gltf",
        br#"{"buffers":[{"uri":"chair.bin"}],
             "images":[{"uri":"Tex/red%20wood.png"},{"uri":"tex/gone.png"},{"uri":"data:image/png;base64,AA"}]}"#,
    );
    place.write("chair/chair.bin", &[1; 10]);
    place.write("other/data.bin", &[1; 10]);
    place.picture("chair/tex/red wood.png", 16, 16);
    place.picture("chair/tex/spare.png", 16, 16);
    place.write("old/box.obj", b"# box\nmtllib box.mtl\nv 0 0 0\n");
    place.write("old/box.mtl", b"newmtl a\nmap_Kd C:\\work\\box.png\n");
    place.picture("old/box.png", 16, 16);
    place.scan();

    assert_eq!(place.find(Filter::default()), ["box", "chair", "spare"]);
    let chair = place.details("chair");
    let roles: Vec<_> = chair.files.iter().map(|file| file.role.as_str()).collect();
    assert_eq!(roles, ["main", "buffer", "texture"]);
    assert_eq!(chair.lost, ["chair/tex/gone.png"]);
    assert_eq!(chair.asset.lost_refs, 1);
    assert_eq!(place.details("box").files.len(), 3);
    assert_eq!(place.find(Filter { broken: true, ..Default::default() }), ["chair"]);

    // The texture shows up later, and stops being lost.
    place.picture("chair/tex/gone.png", 16, 16);
    place.scan();
    assert_eq!(place.details("chair").asset.lost_refs, 0);
    // Without the model, its textures are assets of their own again.
    fs::remove_file(place.disk.path().join("chair/chair.gltf")).unwrap();
    place.scan();
    let names = place.find(Filter { broken: false, ..Default::default() });
    assert!(names.contains(&"red wood".to_string()), "{names:?}");
}

#[test]
fn missing_files_are_marked_and_come_back() {
    let mut place = Place::new();
    place.picture("a.png", 8, 8);
    place.picture("b.png", 8, 8);
    place.scan();
    let id = place.details("a").asset.id;
    assets::choose_kind(&mut place.db, &[id], Some(Kind::Decal)).unwrap();

    let (from, to) = (place.disk.path().join("a.png"), place.disk.path().join("a.away"));
    fs::rename(&from, &to).unwrap();
    assert_eq!(place.scan().missing, 1);
    assert!(place.details("a").asset.missing);
    assert_eq!(place.scan().missing, 0, "it is only news once");

    fs::rename(&to, &from).unwrap();
    place.scan();
    let back = place.details("a");
    assert!(!back.asset.missing);
    assert_eq!((back.asset.id, back.asset.kind.as_str()), (id, "decal"));

    fs::remove_file(&from).unwrap();
    place.scan();
    assert_eq!(libraries::forget_missing(&mut place.db, place.root).unwrap(), 1);
    assert_eq!(place.find(Filter::default()), ["b"]);
    assert!(place.search("a.png").is_empty());
}

#[test]
fn an_unplugged_folder_loses_nothing() {
    let mut place = Place::new();
    place.picture("art/a.png", 8, 8);
    place.scan();
    let away = tempfile::tempdir().unwrap();
    let moved = away.path().join("moved");
    fs::rename(place.disk.path(), &moved).unwrap();
    assert_eq!(place.scan().outcome, Outcome::Offline);
    assert!(!place.details("a").asset.missing);
    assert_eq!(libraries::all(&place.db).unwrap()[0].roots[0].state, "offline");

    libraries::relocate_root(&place.db, place.root, &moved).unwrap();
    let again = place.scan();
    assert_eq!((again.outcome, again.added, again.unchanged), (Outcome::Finished, 0, 1));
    assert!(place.details("a").full_path.contains("moved"));
}

#[test]
fn stopping_keeps_what_was_found_and_marks_nothing() {
    let mut place = Place::new();
    for number in 0..600 {
        place.write(&format!("{number}.obj"), b"v 0 0 0\n");
    }
    let stop = AtomicBool::new(false);
    let summary = scan(&mut place.db, place.root, false, &stop, &mut |progress| {
        if progress.done > 0 && progress.total > 0 {
            stop.store(true, Ordering::Relaxed);
        }
    })
    .unwrap();
    assert_eq!(summary.outcome, Outcome::Stopped);
    assert_eq!((summary.added, summary.missing), (256, 0));
    assert_eq!(place.find(Filter::default()).len(), 256);
    let rest = place.scan();
    assert_eq!((rest.added, rest.unchanged), (344, 256));
}

#[test]
fn words_folders_and_formats_are_found() {
    let mut place = Place::new();
    place.picture("Walls/BrickWall_02.png", 1024, 1024);
    place.picture("Walls/concrete-old.jpg", 256, 256);
    place.picture("Floors/OakPlanks.png", 2048, 1024);
    place.write("100%_done.obj", b"v 0 0 0\n");
    place.scan();
    assert_eq!(place.search("wall bri"), ["BrickWall_02"]);
    assert_eq!(place.search("rickw"), ["BrickWall_02"], "also inside of a word");
    assert_eq!(place.search("walls"), ["BrickWall_02", "concrete-old"]);
    assert_eq!(place.search("floors png"), ["OakPlanks"]);
    assert_eq!(place.search("100%"), ["100%_done"]);
    for strange in ["\"", "* AND (", "' OR 1=1 --", "NEAR(", "%", "_", "-"] {
        place.search(strange);
    }
    let of = |filter| place.find(filter);
    let folder = Filter { root_id: Some(place.root), folder: Some("Walls".into()), ..Default::default() };
    assert_eq!(of(folder).len(), 2);
    assert_eq!(of(Filter { min_pixels: Some(2000), ..Default::default() }), ["OakPlanks"]);
    assert_eq!(of(Filter { formats: vec!["jpg".into(), "obj".into()], ..Default::default() }).len(), 2);
    let textures = Filter { kind: Some(Kind::Texture), formats: vec!["png".into()], ..Default::default() };
    let counts = assets::counts(&place.db, &textures).unwrap();
    assert_eq!(counts.kinds["texture"], 2);
    assert_eq!(counts.formats.len(), 2, "png and jpg are textures");
    let by_pixels = assets::ids(&place.db, &Filter::default(), Sort::Pixels, true).unwrap();
    let first = assets::some(&place.db, &by_pixels[..1]).unwrap();
    assert_eq!(first[0].name, "OakPlanks");
}

#[test]
fn wrong_files_are_reported_and_do_not_stop_the_scan() {
    let mut place = Place::new();
    place.write("fake.png", b"\xFF\xD8\xFF\xE0 really a jpeg");
    place.write("empty.glb", b"");
    place.write("broken.gltf", b"{ not json");
    place.picture("good.png", 8, 8);
    let summary = place.scan();
    assert_eq!((summary.added, summary.problems), (4, 2));
    let problems = libraries::problems(&place.db, place.root).unwrap();
    assert!(problems.iter().any(|one| one.message == "is named PNG but is JPEG"), "{problems:?}");
    assert_eq!(place.details("empty").files[0].content, "empty");
    // They are not read again, but are still wrong.
    assert_eq!(place.scan().problems, 2);
    place.picture("fake.png", 16, 16);
    assert_eq!(place.scan().problems, 1);
    place.write("fake.png", b"\xFF\xD8\xFF\xE0 really a jpeg");
    place.scan();
    let broken = place.find(Filter { broken: true, ..Filter::default() });
    assert!(broken.contains(&"empty".into()) && broken.contains(&"fake".into()), "{broken:?}");
    assert!(!broken.contains(&"good".into()));
}

#[test]
fn folders_cannot_be_in_a_library_twice() {
    let place = Place::new();
    let inside = place.disk.path().join("inside");
    fs::create_dir(&inside).unwrap();
    let error = |folder: &Path| libraries::add_root(&place.db, place.library, folder).unwrap_err();
    assert!(error(&inside).to_string().contains("with it this folder"));
    assert!(error(place.disk.path().parent().unwrap()).to_string().contains("inside of this folder"));
    assert!(error(&inside.join("nothing")).to_string().contains("does not exist"));
    let other = libraries::create(&place.db, "Other").unwrap();
    libraries::add_root(&place.db, other, &inside).unwrap();
    assert!(libraries::create(&place.db, " test ").is_err(), "names are the same in any case");
    libraries::remove(&place.db, other).unwrap();
    assert!(inside.exists(), "files stay");
}

#[test]
fn pictures_are_made_once_and_shrunk() {
    let mut place = Place::new();
    place.picture("big.png", 1000, 500);
    let glow = image::Rgb32FImage::from_fn(400, 200, |x, _| image::Rgb([x as f32 / 20.0; 3]));
    glow.save(place.disk.path().join("sky.hdr")).unwrap();
    place.write("not.png", b"\x89PNG but broken");
    place.scan();
    let cache = tempfile::tempdir().unwrap();
    let make = |name: &str| {
        let source = assets::source(&place.db, place.details(name).asset.id).unwrap();
        thumbs::get(cache.path(), &source, 320)
    };
    let big = make("big").unwrap();
    let small = image::load_from_memory(&big.bytes).unwrap();
    assert_eq!((small.width(), small.height(), big.mime), (320, 160, "image/jpeg"));
    let sky = image::load_from_memory(&make("sky").unwrap().bytes).unwrap().to_rgb8();
    let light = |x| sky.get_pixel(x, 50).0[0];
    // The curve lifts even black a little.
    let steps = [light(0), light(40), light(160), light(310)];
    assert!(steps[0] < 40 && steps.is_sorted() && steps[3] > 200, "{steps:?}");
    assert!(make("not").is_err());
    let size = thumbs::cache_size(cache.path());
    make("big").unwrap();
    assert_eq!(thumbs::cache_size(cache.path()), size);
    thumbs::clear_cache(cache.path()).unwrap();
    assert_eq!(thumbs::cache_size(cache.path()), 0);
}
