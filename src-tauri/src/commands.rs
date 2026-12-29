//! What the window can ask for. Each command only passes on to the core.

use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

use asset_library_core::assets::{Asset, Counts, Details, Filter, Sort};
use asset_library_core::collections::Collection;
use asset_library_core::export::{self, Exported};
use asset_library_core::formats::Kind;
use asset_library_core::libraries::Library;
use asset_library_core::scan::Problem;
use asset_library_core::maps::Map;
use asset_library_core::marks::{Marks, TagCount};
use asset_library_core::thumbs::Drawn;
use asset_library_core::unity::Dress;
use asset_library_core::{assets, collections, copies, libraries, marks, materials, measured, thumbs, Error, Result};
use serde::Serialize;
use tauri::ipc::{Channel, InvokeBody, Request};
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
    assets::counts(&app.counting(), &filter)
}

#[tauri::command(async)]
pub fn asset_total(app: State<App>, filter: Filter) -> Result<i64> {
    assets::total(&app.counting(), &filter)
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
    copies::spare(&app.counting(), &ids)
}

/// The materials that a Unity pack gives a model. None if it is not in such a pack.
#[tauri::command(async)]
pub fn model_dress(app: State<App>, id: i64) -> Result<Vec<Dress>> {
    app.dress(id)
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
    // The file changed or was turned while its picture was made.
    let turned = header("turned") == Some("true");
    if source.modified != modified || source.turned != turned {
        return Ok(());
    }
    if let Some(found) = header("measured") {
        let found = serde_json::from_str(found).map_err(|_| wrong())?;
        measured::store(&db, &source, &found)?;
    }
    drop(db);
    if let Some(reason) = header("reason") {
        let reason = percent_encoding::percent_decode_str(reason).decode_utf8_lossy();
        eprintln!("No picture of {}: {reason}", source.path.display());
    }
    thumbs::keep_drawn(&app.folders.pictures(), &source, bytes)
}

#[tauri::command(async)]
pub fn marks(app: State<App>, ids: Vec<i64>) -> Result<Marks> {
    marks::of(&app.db(), &ids)
}

#[tauri::command(async)]
pub fn set_favorite(app: State<App>, ids: Vec<i64>, on: bool) -> Result<()> {
    marks::set_favorite(&app.db(), &ids, on)
}

#[tauri::command(async)]
pub fn set_turned(app: State<App>, id: i64, on: bool) -> Result<()> {
    marks::set_turned(&app.db(), id, on)
}

#[tauri::command(async)]
pub fn set_note(app: State<App>, id: i64, text: String) -> Result<()> {
    marks::set_note(&app.db(), id, &text)
}

#[tauri::command(async)]
pub fn tags(app: State<App>) -> Result<Vec<TagCount>> {
    marks::tags(&app.db())
}

#[tauri::command(async)]
pub fn add_tags(app: State<App>, ids: Vec<i64>, names: String) -> Result<()> {
    marks::add_tags(&mut app.db(), &ids, &names)
}

#[tauri::command(async)]
pub fn remove_tag(app: State<App>, ids: Vec<i64>, tag: i64) -> Result<()> {
    marks::remove_tag(&mut app.db(), &ids, tag)
}

#[tauri::command(async)]
pub fn rename_tag(app: State<App>, id: i64, name: String) -> Result<()> {
    marks::rename_tag(&mut app.db(), id, &name)
}

#[tauri::command(async)]
pub fn delete_tag(app: State<App>, id: i64) -> Result<()> {
    marks::delete_tag(&app.db(), id)
}

#[tauri::command(async)]
pub fn collections(app: State<App>) -> Result<Vec<Collection>> {
    collections::all(&app.db())
}

#[tauri::command(async)]
pub fn create_collection(app: State<App>, name: String, parent: Option<i64>, project: bool) -> Result<i64> {
    collections::create(&app.db(), &name, parent, project)
}

#[tauri::command(async)]
pub fn rename_collection(app: State<App>, id: i64, name: String) -> Result<()> {
    collections::rename(&app.db(), id, &name)
}

#[tauri::command(async)]
pub fn set_collection_note(app: State<App>, id: i64, text: String) -> Result<()> {
    collections::set_note(&app.db(), id, &text)
}

#[tauri::command(async)]
pub fn move_collection(app: State<App>, id: i64, parent: Option<i64>) -> Result<()> {
    collections::move_to(&app.db(), id, parent)
}

#[tauri::command(async)]
pub fn remove_collection(app: State<App>, id: i64) -> Result<()> {
    collections::remove(&app.db(), id)
}

#[tauri::command(async)]
pub fn add_to_collection(app: State<App>, id: i64, assets: Vec<i64>) -> Result<usize> {
    collections::add(&app.db(), id, &assets)
}

#[tauri::command(async)]
pub fn take_out_of_collection(app: State<App>, id: i64, assets: Vec<i64>, inside: bool) -> Result<()> {
    collections::take_out(&app.db(), id, &assets, inside)
}

#[derive(Serialize)]
pub struct Export {
    files: usize,
    bytes: u64,
    missing: usize,
}

/// What an export would copy.
#[tauri::command(async)]
pub fn export_size(app: State<App>, ids: Vec<i64>) -> Result<Export> {
    let plan = export::plan(&app.db(), &ids)?;
    Ok(Export { files: plan.items.len(), bytes: plan.bytes(), missing: plan.missing.len() })
}

/// Copies assets into a new folder. Nothing comes back if the user stopped it.
#[tauri::command(async)]
pub fn export_assets(
    app: State<App>,
    ids: Vec<i64>,
    target: PathBuf,
    name: String,
    on_progress: Channel<(u64, u64)>,
) -> Result<Option<Exported>> {
    app.stop_export.store(false, Ordering::Relaxed);
    let plan = export::plan(&app.db(), &ids)?;
    export::run(&plan, &target, &name, &mut |done, total| {
        on_progress.send((done, total)).ok();
        !app.stop_export.load(Ordering::Relaxed)
    })
}

#[tauri::command(async)]
pub fn stop_export(app: State<App>) {
    app.stop_export.store(true, Ordering::Relaxed);
}

/// Opens a folder that an export made.
#[tauri::command(async)]
pub fn show_path(handle: AppHandle, path: PathBuf) -> Result<()> {
    existing(&path)?;
    let shown = handle.opener().reveal_item_in_dir(&path);
    shown.map_err(|error| Error::file("show", &path, error))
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

pub fn existing(path: &Path) -> Result<()> {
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

/// What the app itself takes on the disk.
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
