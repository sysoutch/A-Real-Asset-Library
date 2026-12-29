//! What the window can ask for. Each command only passes on to the core.

use std::path::{Path, PathBuf};

use quarry_core::assets::{Asset, Counts, Details, Filter, Sort};
use quarry_core::formats::Kind;
use quarry_core::libraries::Library;
use quarry_core::scan::Problem;
use quarry_core::maps::Map;
use quarry_core::thumbs::Drawn;
use quarry_core::unity::Dress;
use quarry_core::{assets, copies, libraries, materials, measured, models, thumbs, Error, Result};
use serde::Serialize;
use tauri::ipc::{InvokeBody, Request};
use tauri::{AppHandle, State, WebviewWindow};
use tauri_plugin_opener::OpenerExt;

use crate::scanner::Status;
use crate::state::App;

#[tauri::command(async)]
pub fn libraries(app: State<App>) -> Result<Vec<Library>> {
    libraries::all(&app.db())
}

#[tauri::command(async)]
pub fn create_library(app: State<App>, name: String) -> Result<i64> {
    libraries::create(&app.db(), &name)
}

#[tauri::command(async)]
pub fn rename_library(app: State<App>, id: i64, name: String) -> Result<()> {
    libraries::rename(&app.db(), id, &name)
}

#[tauri::command(async)]
pub fn remove_library(app: State<App>, id: i64) -> Result<()> {
    let all = libraries::all(&app.db())?;
    let own = all.iter().find(|library| library.id == id);
    for root in own.into_iter().flat_map(|library| &library.roots) {
        app.scanner.leave(root.id);
    }
    libraries::remove(&app.db(), id)?;
    app.renew_watches()
}

#[tauri::command(async)]
pub fn add_folder(app: State<App>, library_id: i64, path: PathBuf) -> Result<i64> {
    let id = libraries::add_root(&app.db(), library_id, &path)?;
    app.renew_watches()?;
    app.scanner.ask(id, false);
    Ok(id)
}

#[tauri::command(async)]
pub fn remove_folder(app: State<App>, id: i64) -> Result<()> {
    app.scanner.leave(id);
    libraries::remove_root(&app.db(), id)?;
    app.renew_watches()
}

#[tauri::command(async)]
pub fn move_folder(app: State<App>, id: i64, library_id: i64) -> Result<()> {
    libraries::move_root(&app.db(), id, library_id)
}

#[tauri::command(async)]
pub fn relocate_folder(app: State<App>, id: i64, path: PathBuf) -> Result<()> {
    app.scanner.leave(id);
    libraries::relocate_root(&app.db(), id, &path)?;
    app.renew_watches()?;
    app.scanner.ask(id, false);
    Ok(())
}

#[tauri::command(async)]
pub fn forget_missing(app: State<App>, id: i64) -> Result<usize> {
    libraries::forget_missing(&mut app.db(), id)
}

#[tauri::command(async)]
pub fn scan_problems(app: State<App>, id: i64) -> Result<Vec<Problem>> {
    libraries::problems(&app.db(), id)
}

#[tauri::command(async)]
pub fn subfolders(app: State<App>, id: i64) -> Result<Vec<(String, i64)>> {
    assets::folders(&app.db(), id)
}

#[tauri::command(async)]
pub fn asset_ids(
    app: State<App>,
    filter: Filter,
    sort: Sort,
    descending: bool,
) -> Result<Vec<i64>> {
    assets::ids(&app.db(), &filter, sort, descending)
}

#[tauri::command(async)]
pub fn assets(app: State<App>, ids: Vec<i64>) -> Result<Vec<Asset>> {
    assets::some(&app.db(), &ids)
}

#[tauri::command(async)]
pub fn asset_counts(app: State<App>, filter: Filter) -> Result<Counts> {
    assets::counts(&app.db(), &filter)
}

#[tauri::command(async)]
pub fn asset_details(app: State<App>, id: i64) -> Result<Details> {
    assets::details(&app.db(), id)
}

/// The full paths of the main files, in the same order.
#[tauri::command(async)]
pub fn asset_paths(app: State<App>, ids: Vec<i64>) -> Result<Vec<String>> {
    assets::paths(&app.db(), &ids)
}

#[tauri::command(async)]
pub fn choose_kind(app: State<App>, ids: Vec<i64>, kind: Option<Kind>) -> Result<()> {
    assets::choose_kind(&mut app.db(), &ids, kind)
}

/// Says what a texture of a material is for, or takes it out with `None`.
#[tauri::command(async)]
pub fn set_map(app: State<App>, asset_id: i64, file_id: i64, map: Option<Map>) -> Result<()> {
    materials::set_map(&mut app.db(), asset_id, file_id, map)
}

#[tauri::command(async)]
pub fn combine_textures(app: State<App>, ids: Vec<i64>, name: String) -> Result<i64> {
    materials::combine(&mut app.db(), &ids, &name)
}

#[tauri::command(async)]
pub fn split_materials(app: State<App>, ids: Vec<i64>) -> Result<()> {
    materials::split(&mut app.db(), &ids)
}

#[tauri::command(async)]
pub fn forget_map_choices(app: State<App>, ids: Vec<i64>) -> Result<()> {
    materials::forget_choices(&mut app.db(), &ids)
}

#[tauri::command(async)]
pub fn spare_copies(app: State<App>, ids: Vec<i64>) -> Result<(i64, i64)> {
    copies::spare(&app.db(), &ids)
}

/// The materials that a Unity pack gives a model. None if it is not in such a pack.
#[tauri::command(async)]
pub fn model_dress(app: State<App>, id: i64) -> Result<Vec<Dress>> {
    let (root_id, root, path, scanned) = assets::place(&app.db(), id)?;
    // Only models that Unity has seen have this file.
    if !std::fs::exists(format!("{}.meta", path.display())).unwrap_or(false) {
        return Ok(Vec::new());
    }
    let pack = app.pack(root_id, &root, scanned);
    let names = models::material_names(&path).unwrap_or_default();
    Ok(pack.get().map(|index| index.dress(&root, &path, &names)).unwrap_or_default())
}

/// Whether the viewer still has to make the picture of a model.
#[tauri::command(async)]
pub fn model_picture(app: State<App>, id: i64) -> Result<Drawn> {
    let source = assets::source(&app.db(), id)?;
    Ok(thumbs::drawn(&app.folders.pictures(), &source))
}

/// Takes the picture that the viewer made of a model, and what it measured. The
/// picture is the body, as numbers in JSON it would be four times as large.
#[tauri::command(async)]
pub fn keep_model_picture(app: State<App>, request: Request<'_>) -> Result<()> {
    let header = |name: &str| request.headers().get(name).and_then(|value| value.to_str().ok());
    let wrong = || Error::Invalid("The picture came without its model.".into());
    let id = header("asset").and_then(|id| id.parse().ok()).ok_or_else(wrong)?;
    let modified: i64 = header("modified").and_then(|time| time.parse().ok()).ok_or_else(wrong)?;
    let InvokeBody::Raw(bytes) = request.body() else {
        return Err(wrong());
    };
    let db = app.db();
    let source = assets::source(&db, id)?;
    // The file changed while its picture was made.
    if source.modified != modified {
        return Ok(());
    }
    if let Some(found) = header("measured") {
        let found = serde_json::from_str(found).map_err(|_| wrong())?;
        measured::store(&db, &source, &found)?;
    }
    drop(db);
    thumbs::keep_drawn(&app.folders.pictures(), &source, bytes)
}

#[tauri::command(async)]
pub fn start_scan(app: State<App>, ids: Vec<i64>, everything: bool) {
    for id in ids {
        app.scanner.ask(id, everything);
    }
}

#[tauri::command(async)]
pub fn stop_scans(app: State<App>) {
    app.scanner.stop();
}

#[tauri::command(async)]
pub fn scan_status(app: State<App>) -> Status {
    app.scanner.status()
}

fn existing(path: &Path) -> Result<()> {
    match path.exists() {
        true => Ok(()),
        false => Err(Error::NotFound(format!("{} is not there any more.", path.display()))),
    }
}

/// Opens the file manager with the file selected.
#[tauri::command(async)]
pub fn show_in_folder(app: State<App>, handle: AppHandle, id: i64) -> Result<()> {
    let path = assets::source(&app.db(), id)?.path;
    existing(&path)?;
    let shown = handle.opener().reveal_item_in_dir(&path);
    shown.map_err(|error| Error::file("show", &path, error))
}

/// Opens the file with the program that Windows has for it.
#[tauri::command(async)]
pub fn open_file(app: State<App>, handle: AppHandle, id: i64) -> Result<()> {
    let path = assets::source(&app.db(), id)?.path;
    open(&handle, &path)
}

#[tauri::command(async)]
pub fn show_folder(app: State<App>, handle: AppHandle, id: i64) -> Result<()> {
    let path = libraries::root_path(&app.db(), id)?;
    open(&handle, &path)
}

fn open(handle: &AppHandle, path: &Path) -> Result<()> {
    existing(path)?;
    let opened = handle.opener().open_path(path.to_string_lossy(), None::<&str>);
    opened.map_err(|error| Error::file("open", path, error))
}

#[derive(Serialize)]
pub struct Storage {
    folder: String,
    database: u64,
    pictures: u64,
}

/// What Quarry itself takes on the disk.
#[tauri::command(async)]
pub fn storage(app: State<App>) -> Storage {
    let database = std::fs::metadata(app.folders.database());
    Storage {
        folder: app.folders.data.display().to_string(),
        database: database.map_or(0, |data| data.len()),
        pictures: thumbs::cache_size(&app.folders.pictures()),
    }
}

#[tauri::command(async)]
pub fn clear_pictures(app: State<App>) -> Result<()> {
    thumbs::clear_cache(&app.folders.pictures())
}

#[tauri::command(async)]
pub fn watching(app: State<App>) -> Result<bool> {
    app.is_watching()
}

#[tauri::command(async)]
pub fn set_watching(app: State<App>, on: bool) -> Result<()> {
    app.set_watching(on)
}

/// The window stays hidden until there is something to see in it.
#[tauri::command]
pub fn window_ready(window: WebviewWindow) {
    window.show().ok();
    window.set_focus().ok();
}
