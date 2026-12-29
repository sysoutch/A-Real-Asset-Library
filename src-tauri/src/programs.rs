//! Commands about other programs: their projects, and importing into them.

use std::path::PathBuf;
use std::sync::atomic::Ordering;

use quarry_core::{Error, Result};
use quarry_integrations::import::{self, Checked, Report};
use quarry_integrations::store::{self, Connection, Event, Import, Known, Recent};
use quarry_integrations::{by_id, Options};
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

/// Connects a project to one in Quarry, or to a new one.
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
    let program = chosen.ok_or_else(|| {
        Error::NotFound(format!("{} was not found on this computer. Choose where it is in the settings.", connection.program_name))
    })?;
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

#[tauri::command(async)]
pub fn check_import(app: State<App>, connection: i64, ids: Vec<i64>, options: Options) -> Result<Vec<Checked>> {
    import::check(&|| app.db(), connection, &ids, &options)
}

#[tauri::command(async)]
pub fn import_assets(
    app: State<App>,
    connection: i64,
    ids: Vec<i64>,
    options: Options,
    on_progress: Channel<(usize, String)>,
) -> Result<Report> {
    app.stop_import.store(false, Ordering::Relaxed);
    import::import(&|| app.db(), connection, &ids, &options, &app.stop_import, &|done, name| {
        on_progress.send((done, name.into())).ok();
    })
}

#[tauri::command(async)]
pub fn stop_import(app: State<App>) {
    app.stop_import.store(true, Ordering::Relaxed);
}
