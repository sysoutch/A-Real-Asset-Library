//! Commands about other programs: their projects, and importing into them.

use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

use asset_library_core::{assets, thumbs, Error, Result};
use asset_library_integrations::import::{self, Checked, Library, Report};
use asset_library_integrations::store::{self, Connection, Event, Import, Known, Recent};
use asset_library_integrations::{by_id, Options, BLENDER};
use tauri::ipc::Channel;
use tauri::State;

use crate::commands::existing;
use crate::state::App;

#[tauri::command(async)]
pub fn programs(app: State<App>) -> Result<Vec<Known>> {
    store::programs(&app.db())
}

/// `None` goes back to the newest one that is found.
#[tauri::command(async)]
pub fn choose_program(app: State<App>, program: String, path: Option<PathBuf>) -> Result<()> {
    store::choose(&app.db(), &program, path.as_deref())
}

#[tauri::command(async)]
pub fn recent_projects(app: State<App>, program: String) -> Result<Vec<Recent>> {
    let connected = store::connections(&app.db())?;
    store::recent(&connected, &program)
}

#[tauri::command(async)]
pub fn connections(app: State<App>) -> Result<Vec<Connection>> {
    store::connections(&app.db())
}

/// Connects a project to one in the app, or to a new one.
#[tauri::command(async)]
pub fn connect_project(app: State<App>, program: String, path: PathBuf, collection: Option<i64>) -> Result<Connection> {
    let db = app.db();
    let id = store::connect(&db, &program, &path, collection)?;
    store::connection(&db, id)
}

#[tauri::command(async)]
pub fn disconnect_project(app: State<App>, id: i64) -> Result<()> {
    store::disconnect(&app.db(), id)
}

/// Starts the program with the project.
#[tauri::command(async)]
pub fn open_project(app: State<App>, id: i64) -> Result<()> {
    let (connection, chosen) = {
        let db = app.db();
        let connection = store::connection(&db, id)?;
        let chosen = store::chosen(&db, by_id(&connection.program)?)?;
        (connection, chosen)
    };
    existing(&connection.path)?;
    let program = by_id(&connection.program)?.installation_for(&connection.path, chosen)?;
    let mut command = by_id(&connection.program)?.open(&program, &connection.path);
    command.spawn().map(drop).map_err(|error| Error::file("start", &program, error))
}

/// What was imported into a project, and what changed since.
#[tauri::command(async)]
pub fn imports(app: State<App>, connection: i64) -> Result<Vec<Import>> {
    let db = app.db();
    let connection = store::connection(&db, connection)?;
    store::imports(&db, &connection, None)
}

/// The projects that an asset was imported into.
#[tauri::command(async)]
pub fn imports_of_asset(app: State<App>, id: i64) -> Result<Vec<Import>> {
    let db = app.db();
    let mut found = Vec::new();
    for connection in store::connections(&db)? {
        found.extend(store::import_of(&db, &connection, id)?);
    }
    Ok(found)
}

#[tauri::command(async)]
pub fn import_history(app: State<App>, connection: i64) -> Result<Vec<Event>> {
    store::history(&app.db(), connection)
}

/// Gives an import what it needs from the rest of the app.
fn with_library<T>(app: &App, work: impl FnOnce(&Library) -> Result<T>) -> Result<T> {
    let blender = store::chosen(&app.db(), by_id(BLENDER)?)?;
    work(&Library {
        db: &|| app.db(),
        // Without them, materials of models just stay plain.
        dress: &|id| app.dress(id).unwrap_or_default(),
        picture: &|id| picture(app, id),
        blender,
        unpacked: app.folders.unpacked(),
    })
}

/// Opens an asset in a program, in a scene of its own.
#[tauri::command(async)]
pub fn show_in_program(app: State<App>, program: String, id: i64) -> Result<()> {
    let program = by_id(&program)?;
    let path = program.installation_for(Path::new(""), store::chosen(&app.db(), program)?)?;
    let workshop = app.folders.opened().join(format!("{}-{id}", program.about().id));
    with_library(&app, |library| import::show(library, program, &path, id, &workshop))
}

fn picture(app: &App, id: i64) -> Option<Vec<u8>> {
    /// As large as the small tiles.
    const SIDE: u32 = 320;
    let source = assets::source(&app.db(), id).ok()?;
    thumbs::get(&app.folders.pictures(), &source, SIDE).ok().map(|thumb| thumb.bytes)
}

#[tauri::command(async)]
pub fn check_import(app: State<App>, connection: i64, ids: Vec<i64>, options: Options) -> Result<Vec<Checked>> {
    with_library(&app, |library| import::check(library, connection, &ids, &options))
}

#[tauri::command(async)]
pub fn import_assets(
    app: State<App>,
    connection: i64,
    ids: Vec<i64>,
    options: Options,
    on_progress: Channel<(usize, usize, String)>,
) -> Result<Report> {
    app.stop_import.store(false, Ordering::Relaxed);
    let progress = |done: usize, total: usize, name: &str| {
        on_progress.send((done, total, name.into())).ok();
    };
    with_library(&app, |library| import::import(library, connection, &ids, &options, &app.stop_import, &progress))
}

#[tauri::command(async)]
pub fn stop_import(app: State<App>) {
    app.stop_import.store(true, Ordering::Relaxed);
}
