//! An import from start to end: check, plan, write, remember.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::MutexGuard;

use quarry_core::formats::{Family, Format};
use quarry_core::maps::Map;
use quarry_core::Result;
use rusqlite::Connection as Db;
use serde::Serialize;

use crate::plan::{Finding, Names, Plan, PlannedFile};
use crate::run::run;
use crate::store::{self, Connection, Import, Status};
use crate::textures::look_ahead;
use crate::{by_id, Existing, Item, Options};

/// How to get at the database. It is asked for again and again, so that nobody else has
/// to wait while files are written.
pub type Library<'a> = dyn Fn() -> MutexGuard<'a, Db> + 'a;

/// What an import does with an asset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Action {
    Add,
    /// The library has something newer, and nobody changed the files in the project.
    Update,
    /// Replaces what is there, because the user said so.
    Replace,
    Copy,
    Skip,
    /// It cannot be imported, the findings say why.
    Impossible,
}

#[derive(Debug, Serialize)]
pub struct Checked {
    pub id: i64,
    pub name: String,
    pub kind: String,
    /// If it was imported before.
    pub status: Option<Status>,
    pub action: Action,
    pub findings: Vec<Finding>,
    pub files: Vec<PlannedFile>,
    /// The settings that make a difference for it, by their names in [`Options`].
    pub uses: Vec<&'static str>,
    #[serde(skip)]
    plan: Plan,
}

fn action(status: Option<Status>, options: &Options) -> Action {
    match (status, options.existing) {
        (None | Some(Status::Removed), _) => Action::Add,
        (Some(Status::Outdated), Existing::Copy) => Action::Copy,
        (Some(Status::Outdated), _) => Action::Update,
        (_, Existing::Skip) => Action::Skip,
        (_, Existing::Replace) => Action::Replace,
        (_, Existing::Copy) => Action::Copy,
    }
}

fn uses(item: &Item) -> Vec<&'static str> {
    let details = &item.details;
    let has = |wanted: Map| {
        details.textures.iter().any(|map| !map.missing && map.map.parts().iter().any(|(_, part)| *part == wanted))
    };
    let is_picture = !details.textures.is_empty()
        || Format::from_id(&details.asset.format).is_some_and(|format| format.family == Family::Picture);
    let all = [
        ("largest", is_picture),
        ("normals", has(Map::Normal)),
        ("transparency", has(Map::Opacity)),
        ("depth", has(Map::Height)),
    ];
    all.into_iter().filter(|(_, used)| *used).map(|(name, _)| name).collect()
}

fn plan_all(connection: &Connection, items: &[Item], earlier: Vec<Import>, options: &Options) -> Result<Vec<Checked>> {
    let program = by_id(&connection.program)?;
    let mut earlier: HashMap<i64, Import> = earlier.into_iter().map(|import| (import.asset_id, import)).collect();
    let mut names = Names::new(&connection.path, &options.folder)?;
    let action_of = |item: &Item, earlier: &HashMap<i64, Import>| {
        action(earlier.get(&item.details.asset.id).map(|import| import.status), options)
    };
    let wanted: Vec<&Item> = items.iter().filter(|item| action_of(item, &earlier) != Action::Skip).collect();
    look_ahead(&wanted, options);
    let mut all = Vec::with_capacity(items.len());
    for item in items {
        let asset = &item.details.asset;
        let mut action = action_of(item, &earlier);
        let import = earlier.remove(&asset.id);
        let status = import.as_ref().map(|import| import.status);
        let places = import.filter(|_| action != Action::Copy).map(|import| import.targets);
        names.replace(places.unwrap_or_default().into_iter().collect());
        let plan = match action {
            Action::Skip => Plan::default(),
            // One broken file should not stop all the others.
            _ => program.plan(item, options, &mut names).unwrap_or_else(|error| Plan::blocked(error.to_string())),
        };
        if plan.is_blocked() {
            action = Action::Impossible;
        }
        all.push(Checked {
            id: asset.id,
            name: asset.name.clone(),
            kind: asset.kind.clone(),
            status,
            action,
            findings: plan.findings.clone(),
            files: plan.files(),
            uses: uses(item),
            plan,
        });
    }
    Ok(all)
}

fn gather(library: &Library, connection: i64, ids: &[i64]) -> Result<(Connection, Vec<Item>, Vec<Import>)> {
    let db = library();
    let connection = store::connection(&db, connection)?;
    let items = store::items(&db, ids)?;
    let mut earlier = Vec::new();
    for &id in ids {
        earlier.extend(store::import_of(&db, &connection, id)?);
    }
    Ok((connection, items, earlier))
}

/// What an import would do. Only reads.
pub fn check(library: &Library, connection: i64, ids: &[i64], options: &Options) -> Result<Vec<Checked>> {
    let (connection, items, earlier) = gather(library, connection, ids)?;
    plan_all(&connection, &items, earlier, options)
}

#[derive(Debug, Default, Serialize)]
pub struct Report {
    pub imported: usize,
    pub updated: usize,
    pub skipped: usize,
    pub files: usize,
    /// The names of assets, and what went wrong.
    pub failed: Vec<(String, String)>,
    pub stopped: bool,
}

/// Imports assets one after the other. Whatever happens to one, the others are done.
/// `on_progress` gets how many are done, and the name of the next one.
pub fn import(
    library: &Library,
    connection: i64,
    ids: &[i64],
    options: &Options,
    stop: &AtomicBool,
    on_progress: &dyn Fn(usize, &str),
) -> Result<Report> {
    let (connection, items, earlier) = gather(library, connection, ids)?;
    let checked = plan_all(&connection, &items, earlier, options)?;
    store::keep_options(&library(), connection.id, options)?;
    let mut report = Report::default();
    for (at, (item, checked)) in items.iter().zip(&checked).enumerate() {
        on_progress(at, &checked.name);
        if stop.load(Ordering::Relaxed) {
            report.stopped = true;
            break;
        }
        if checked.action == Action::Skip {
            report.skipped += 1;
            continue;
        }
        if checked.action == Action::Impossible {
            let why = checked.findings.iter().rfind(|finding| finding.level == crate::plan::Level::Blocker);
            report.failed.push((checked.name.clone(), why.map_or_else(String::new, |why| why.text.clone())));
            continue;
        }
        let done = run(&checked.plan, &connection.path, stop)
            .and_then(|done| if done { store::prints(item, &checked.plan, &connection.path).map(Some) } else { Ok(None) });
        match done {
            Ok(Some(prints)) => {
                let updated = matches!(checked.action, Action::Update | Action::Replace);
                store::remember(&mut library(), &connection, item, prints, updated)?;
                report.files += checked.plan.steps.len();
                *(if updated { &mut report.updated } else { &mut report.imported }) += 1;
            }
            Ok(None) => {
                report.stopped = true;
                break;
            }
            Err(error) => {
                store::write_history(&library(), connection.id, &checked.name, "failed", &error.to_string())?;
                report.failed.push((checked.name.clone(), error.to_string()));
            }
        }
    }
    on_progress(ids.len(), "");
    Ok(report)
}
