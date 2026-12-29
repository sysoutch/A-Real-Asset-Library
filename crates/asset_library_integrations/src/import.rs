//! An import from start to end: check, plan, write, remember.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::MutexGuard;

use asset_library_core::export::folder_name;
use asset_library_core::formats::{Family, Format};
use asset_library_core::maps::Map;
use asset_library_core::unity::Dress;
use asset_library_core::{Error, Result};
use rayon::prelude::*;
use rusqlite::Connection as Db;
use serde::Serialize;

use crate::convert::{convert, Conversion};
use crate::gltf::Document;
use crate::plan::{Finding, Make, Names, Plan, PlannedFile};
use crate::run::run;
use crate::store::{self, Connection, Import, Status};
use crate::unreal::{grow, Growth};
use crate::textures::{look_ahead, Asset, Look};
use crate::{by_id, Existing, Helper, Item, Options, Program, BLENDER};

/// What an import needs to know from the rest of the app.
pub struct Library<'a> {
    /// The database. It is asked for again and again, so that nobody else has to wait
    /// while files are written.
    pub db: &'a dyn Fn() -> MutexGuard<'a, Db>,
    /// What the pack around a model says about its materials.
    pub dress: &'a dyn Fn(i64) -> Vec<Dress>,
    /// The small picture of an asset, if there is one.
    pub picture: &'a dyn Fn(i64) -> Option<Vec<u8>>,
    /// Converts files if it is there.
    pub blender: Option<PathBuf>,
    /// For pictures out of glTF files. Nothing in it is needed after an import.
    pub unpacked: PathBuf,
}

/// Everything that is looked up before the plans.
struct Start {
    connection: Connection,
    items: Vec<Item>,
    earlier: Vec<Import>,
    options: Options,
}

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

impl Checked {
    /// Something will be written for it.
    fn is_wanted(&self) -> bool {
        !matches!(self.action, Action::Skip | Action::Impossible)
    }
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

fn uses(item: &Item, program: &dyn Program) -> Vec<&'static str> {
    let details = &item.details;
    let own = details.textures.iter().filter(|map| !map.missing).map(|map| map.map);
    let of_looks = item.looks.iter().flat_map(|look| look.textures.iter().map(|(map, ..)| *map));
    let maps: Vec<Map> = own.chain(of_looks).collect();
    let has = |wanted: Map| maps.iter().any(|map| map.parts().iter().any(|(_, part)| *part == wanted));
    let is_picture = !maps.is_empty()
        || Format::from_id(&details.asset.format).is_some_and(|format| format.family == Family::Picture);
    let all = [
        ("largest", is_picture),
        ("normals", has(Map::Normal)),
        // What a model came with says itself what its opacity means.
        ("transparency", has(Map::Opacity) && item.looks.is_empty()),
        ("depth", has(Map::Height) && program.has_heights()),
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
    let mut helper = program.helper().filter(|helper| is_needed(helper, &connection.path));
    let mut all = Vec::with_capacity(items.len());
    for item in items {
        let asset = &item.details.asset;
        let mut action = action_of(item, &earlier);
        let import = earlier.remove(&asset.id);
        let status = import.as_ref().map(|import| import.status);
        let places = import.filter(|_| action != Action::Copy).map(|import| import.targets);
        names.replace(places.unwrap_or_default().into_iter().collect());
        let mut plan = match action {
            Action::Skip => Plan::default(),
            // One broken file should not stop all the others.
            _ => program.plan(item, options, &mut names).unwrap_or_else(|error| Plan::blocked(error.to_string())),
        };
        if plan.is_blocked() {
            action = Action::Impossible;
        } else if let Some(helper) = helper.take_if(|_| action != Action::Skip) {
            plan.info(format!("The app also puts {} into the project. It makes the materials there.", helper.path));
        }
        all.push(Checked {
            id: asset.id,
            name: asset.name.clone(),
            kind: asset.kind.clone(),
            status,
            action,
            findings: plan.findings.clone(),
            files: plan.files(),
            uses: uses(item, program),
            plan,
        });
    }
    Ok(all)
}

fn dress(item: &mut Item, library: &Library) {
    let dresses = (library.dress)(item.details.asset.id);
    item.looks = dresses.iter().map(|dress| Look::of_dress(dress, &item.details.root)).collect();
}

/// Starts a program with an asset. `workshop` is a folder of its own for it.
pub fn show(library: &Library, program: &dyn Program, path: &Path, id: i64, workshop: &Path) -> Result<()> {
    let mut item = store::items(&(library.db)(), &[id])?.remove(0);
    dress(&mut item, library);
    let asset = Asset::of(&item);
    if let Some(finding) = asset.unusable().and_then(|plan| plan.findings.into_iter().next()) {
        return Err(Error::Invalid(finding.text));
    }
    let Some(format) = asset.format else { return Err(Error::Invalid("This format is not known.".into())) };
    std::fs::create_dir_all(workshop).map_err(|error| Error::file("create the folder", workshop, error))?;
    let options = Options { blender: library.blender.is_some(), ..Options::default() };
    let mut command = if program.about().id == BLENDER && format.id != "blend" {
        // It has its own importers, and the app knows more about materials than some files do.
        Conversion::model(&item, &asset, "", false, &options, &mut Plan::default()).open(path, workshop)?
    } else {
        let ending = program.bridge().filter(|_| !program.shows(format));
        let file = match (ending, &library.blender) {
            (Some(ending), Some(blender)) => {
                let make = match item.looks.is_empty() {
                    true => Conversion::plain(&item, &asset, ending, true),
                    false => Conversion::model(&item, &asset, ending, false, &options, &mut Plan::default()),
                };
                convert(blender, &[(&make, None)], workshop, &AtomicBool::new(false), &mut |_| {})?;
                let file = workshop.join(format!("{}{ending}", folder_name(asset.name)));
                make.take(&file)?;
                file
            }
            _ => asset.main.clone(),
        };
        program.show(path, &file, workshop)?
    };
    command.spawn().map(drop).map_err(|error| Error::file("start", path, error))
}

/// Puts the file into the project that a program needs there. Somebody who changed it
/// keeps their own, unless this one is newer.
fn help(helper: &Helper, project: &Path) -> Result<()> {
    if !is_needed(helper, project) {
        return Ok(());
    }
    let path = project.join(helper.path);
    let problem = |error: std::io::Error| Error::file("write", &path, error);
    std::fs::create_dir_all(path.parent().unwrap_or(project)).map_err(problem)?;
    std::fs::write(&path, helper.text).map_err(problem)
}

/// The first line of a helper has its version.
fn is_needed(helper: &Helper, project: &Path) -> bool {
    let there = std::fs::read_to_string(project.join(helper.path)).ok();
    there.is_none_or(|there| there.lines().next() != helper.text.lines().next())
}

fn gather(library: &Library, connection: i64, ids: &[i64], options: &Options) -> Result<Start> {
    let db = (library.db)();
    let connection = store::connection(&db, connection)?;
    let mut items = store::items(&db, ids)?;
    let mut earlier = Vec::new();
    for &id in ids {
        earlier.extend(store::import_of(&db, &connection, id)?);
    }
    let chosen = store::chosen(&db, by_id(&connection.program)?)?;
    drop(db);
    let unpacks = by_id(&connection.program)?.unpacks();
    let unpacked = library.unpacked.as_path();
    items.par_iter_mut().for_each(|item| {
        if unpacks && ["glb", "gltf"].contains(&item.details.asset.format.as_str()) {
            // A broken file is something for the plan to say.
            item.looks = Document::looks(item, unpacked).unwrap_or_default();
        }
    });
    for item in &mut items {
        // Other formats bring their own materials.
        if ["fbx", "obj"].contains(&item.details.asset.format.as_str()) {
            dress(item, library);
        }
    }
    let options = Options { blender: library.blender.is_some(), chosen, ..options.clone() };
    Ok(Start { connection, items, earlier, options })
}

/// The plan with all files that other programs made in the meantime.
fn settle(plan: &Plan) -> Result<Plan> {
    let mut settled = Plan::default();
    for step in &plan.steps {
        match &step.make {
            Make::Grown(growth) => settled.steps.extend(growth.steps()?),
            _ => settled.steps.push(step.clone()),
        }
    }
    Ok(settled)
}

/// What an import would do. Only reads.
pub fn check(library: &Library, connection: i64, ids: &[i64], options: &Options) -> Result<Vec<Checked>> {
    let start = gather(library, connection, ids, options)?;
    plan_all(&start.connection, &start.items, start.earlier, &start.options)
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
/// `on_progress` gets how much is done, of how much, and what comes next.
pub fn import(
    library: &Library,
    connection: i64,
    ids: &[i64],
    options: &Options,
    stop: &AtomicBool,
    on_progress: &dyn Fn(usize, usize, &str),
) -> Result<Report> {
    let Start { connection, items, earlier, options } = gather(library, connection, ids, options)?;
    let checked = plan_all(&connection, &items, earlier, &options)?;
    store::keep_options(&(library.db)(), connection.id, &options)?;
    let mut report = Report::default();

    let wanted = || checked.iter().filter(|one| one.is_wanted()).flat_map(|one| one.plan.steps.iter().map(|step| (one.id, step)));
    let conversions: Vec<(i64, &Conversion)> = wanted()
        .filter_map(|(id, step)| match &step.make {
            Make::Converted(conversion) => Some((id, conversion.as_ref())),
            Make::Grown(growth) => Some((id, growth.conversion()?)),
            _ => None,
        })
        .collect();
    let growths: Vec<&Growth> = wanted()
        .filter_map(|(_, step)| if let Make::Grown(growth) = &step.make { Some(growth.as_ref()) } else { None })
        .collect();
    let before = conversions.len() + growths.len();
    let total = before + items.len();
    // Has to live until the files are in their places.
    let workshop = tempfile::tempdir().map_err(|error| Error::File(format!("Could not make a folder for conversions: {error}")))?;
    if let (Some(blender), false) = (&library.blender, conversions.is_empty()) {
        on_progress(0, total, "Starting Blender");
        let all: Vec<_> = conversions.iter().map(|(id, conversion)| (*conversion, (library.picture)(*id))).collect();
        let mut on_start = |at: usize| on_progress(at, total, &format!("Blender works on {}", conversions[at].1.name()));
        if !convert(blender, &all, workshop.path(), stop, &mut on_start)? {
            report.stopped = true;
            return Ok(report);
        }
    }
    if !growths.is_empty() {
        let editor = by_id(&connection.program)?.installation_for(&connection.path, options.chosen.clone())?;
        let done = conversions.len();
        on_progress(done, total, "Starting Unreal, which takes about half a minute");
        let mut on_start = |at: usize| on_progress(done + at, total, &format!("Unreal works on {}", growths[at].name()));
        if !grow(&editor, &growths, workshop.path(), stop, &mut on_start)? {
            report.stopped = true;
            return Ok(report);
        }
    }
    if let Some(helper) = by_id(&connection.program)?.helper().filter(|_| checked.iter().any(Checked::is_wanted)) {
        help(&helper, &connection.path)?;
    }
    for (at, (item, checked)) in items.iter().zip(&checked).enumerate() {
        on_progress(before + at, total, &checked.name);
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
        let done = settle(&checked.plan).and_then(|plan| {
            let files = plan.steps.len();
            let done = run(&plan, &connection.path, stop)?;
            Ok(if done { Some((store::prints(item, &plan, &connection.path)?, files)) } else { None })
        });
        match done {
            Ok(Some((prints, files))) => {
                let updated = matches!(checked.action, Action::Update | Action::Replace);
                store::remember(&mut (library.db)(), &connection, item, prints, updated)?;
                report.files += files;
                *(if updated { &mut report.updated } else { &mut report.imported }) += 1;
            }
            Ok(None) => {
                report.stopped = true;
                break;
            }
            Err(error) => {
                store::write_history(&(library.db)(), connection.id, &checked.name, "failed", &error.to_string())?;
                report.failed.push((checked.name.clone(), error.to_string()));
            }
        }
    }
    std::fs::remove_dir_all(&library.unpacked).ok();
    on_progress(total, total, "");
    Ok(report)
}
