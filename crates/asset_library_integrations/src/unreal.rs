//! Unreal Engine. Only Unreal itself can write its assets. So it makes them in an empty
//! project, at the places that they will have, and the app copies the finished files. That
//! is what "Migrate" in Unreal does too. The project of the user is never opened for it.
//!
//! What Unreal does there is in `scripts/unreal.py`.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, OnceLock};

use asset_library_core::formats::{Family, Format, Kind};
use asset_library_core::{Error, Result};
use serde_json::{json, Value};

use crate::convert::{looks, opens, paint, pictures_of, Conversion};
use crate::gltf::{Document, Pack};
use crate::installed::{known_folder, newest_first, numbers, Installation};
use crate::outside::work_off;
use crate::pictures::Green;
use crate::plan::{Make, Names, Plan, Step, Target};
use crate::run::write;
use crate::textures::{Asset, Look};
use crate::{About, Found, Item, Options, Program};

pub struct Unreal;

static ABOUT: About = About {
    id: "unreal",
    name: "Unreal Engine",
    tested: "5.7",
    project: Some("A folder with a .uproject file in it"),
    after: Some("They are in the content browser, in the folder AssetLibrary. If the project is open, that takes a few seconds."),
};

const EDITOR: &str =
    if cfg!(windows) { "Engine/Binaries/Win64/UnrealEditor.exe" } else { "Engine/Binaries/Linux/UnrealEditor" };
/// The same without a window.
const WORKER: &str = if cfg!(windows) { "UnrealEditor-Cmd.exe" } else { "UnrealEditor-Cmd" };
const SCRIPT: &str = include_str!("../scripts/unreal.py");
/// Below the project. In Unreal it is called "/Game".
const CONTENT: &str = "Content";
/// Everything that the app brings is in this folder.
const HOME: &str = "AssetLibrary";
/// The first version whose scripts can do what is needed.
const OLDEST: [u32; 2] = [5, 4];

/// What Unreal reads by itself.
const MODELS: [&str; 4] = ["fbx", "obj", "glb", "gltf"];
const PICTURES: [&str; 8] = ["png", "jpg", "tga", "tiff", "psd", "exr", "hdr", "bmp"];
const SOUNDS: [&str; 4] = ["wav", "ogg", "flac", "aiff"];

/// Where Unreal is installed, as its launcher says.
fn launched() -> Vec<PathBuf> {
    let list = known_folder("ProgramData").map(|folder| folder.join("Epic/UnrealEngineLauncher/LauncherInstalled.dat"));
    let text = list.and_then(|list| std::fs::read_to_string(list).ok());
    let list = text.and_then(|text| serde_json::from_str::<Value>(&text).ok()).unwrap_or_default();
    let entries = list["InstallationList"].as_array().cloned().unwrap_or_default();
    let mut folders: Vec<PathBuf> = entries
        .iter()
        .filter(|entry| entry["AppName"].as_str().is_some_and(|name| name.starts_with("UE_")))
        .filter_map(|entry| entry["InstallLocation"].as_str().map(PathBuf::from))
        .collect();
    folders.sort();
    folders.dedup();
    folders
}

fn uproject(folder: &Path) -> Option<PathBuf> {
    let is_project = |path: &PathBuf| path.extension().is_some_and(|ending| ending.eq_ignore_ascii_case("uproject"));
    if is_project(&folder.to_path_buf()) && folder.is_file() {
        return Some(folder.into());
    }
    std::fs::read_dir(folder).ok()?.flatten().map(|entry| entry.path()).find(is_project)
}

/// The version that a project belongs to: "5.7", or an id for engines that somebody built.
fn association(project: &Path) -> Option<String> {
    let text = std::fs::read_to_string(uproject(project)?).ok()?;
    let settings: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
    settings["EngineAssociation"].as_str().map(str::to_string)
}

/// Engines that were built or registered by hand have an id in the registry.
#[cfg(windows)]
fn registered(id: &str) -> Option<PathBuf> {
    let builds = windows_registry::CURRENT_USER.open(r"Software\Epic Games\Unreal Engine\Builds").ok()?;
    builds.get_string(id).ok().map(PathBuf::from)
}

#[cfg(not(windows))]
fn registered(_id: &str) -> Option<PathBuf> {
    None
}

impl Program for Unreal {
    fn about(&self) -> &'static About {
        &ABOUT
    }

    fn installations(&self) -> Vec<Installation> {
        newest_first(launched().into_iter().map(|folder| folder.join(EDITOR)), ABOUT.tested)
    }

    /// Each version keeps its own list.
    fn recent(&self) -> Vec<PathBuf> {
        let Some(home) = known_folder("LOCALAPPDATA").map(|folder| folder.join("UnrealEngine")) else { return Vec::new() };
        let versions = std::fs::read_dir(home).into_iter().flatten().flatten();
        let mut projects: Vec<(String, PathBuf)> = Vec::new();
        for version in versions {
            let settings = version.path().join("Saved/Config/WindowsEditor/EditorSettings.ini");
            for line in std::fs::read_to_string(settings).unwrap_or_default().lines() {
                let Some(entry) = line.strip_prefix("RecentlyOpenedProjectFiles=") else { continue };
                let field = |start: &str, end: char| Some(entry.split_once(start)?.1.split(end).next()?.to_string());
                let Some(file) = field("ProjectName=\"", '"').map(PathBuf::from) else { continue };
                let time = field("LastOpenTime=", ')').unwrap_or_default();
                projects.extend(file.parent().map(|folder| (time, folder.to_path_buf())));
            }
        }
        projects.sort_by(|one, other| other.cmp(one));
        let mut folders: Vec<PathBuf> = Vec::new();
        for (_, folder) in projects {
            if !folders.contains(&folder) {
                folders.push(folder);
            }
        }
        folders
    }

    fn project(&self, path: &Path) -> Result<Found> {
        let file = uproject(path).ok_or_else(|| {
            Error::Invalid(format!("{} is no project of Unreal. There is no .uproject file in it.", path.display()))
        })?;
        let name = file.file_stem().map_or_else(|| "Game".into(), |name| name.to_string_lossy().into_owned());
        Ok(Found { path: file.parent().unwrap_or(path).into(), name })
    }

    /// Assets of a newer version cannot be opened in an older one.
    fn installation_for(&self, project: &Path, chosen: Option<PathBuf>) -> Result<PathBuf> {
        let wanted = association(project).unwrap_or_default();
        let fits = |path: &PathBuf| {
            let version = Installation::of(path, ABOUT.tested).map(|one| numbers(&one.version)).unwrap_or_default();
            let wanted = numbers(&wanted);
            !wanted.is_empty() && version.starts_with(&wanted)
        };
        let known = launched().into_iter().map(|folder| folder.join(EDITOR)).chain(chosen).find(fits);
        let own = known.or_else(|| Some(registered(&wanted)?.join(EDITOR)).filter(|path| path.is_file()));
        own.ok_or_else(|| {
            let version = if numbers(&wanted).is_empty() { "an Unreal Engine".into() } else { format!("Unreal {wanted}") };
            Error::NotFound(format!("The project was made with {version} that was not found on this computer."))
        })
    }

    fn has_heights(&self) -> bool {
        false
    }

    /// Its own materials of glTF leave out the colors in the points.
    fn unpacks(&self) -> bool {
        true
    }

    fn plan(&self, item: &Item, options: &Options, names: &mut Names) -> Result<Plan> {
        let asset = Asset::of(item);
        if let Some(plan) = asset.unusable() {
            return Ok(plan);
        }
        let engine = self.installation_for(names.project(), options.chosen.clone())?;
        let version = Installation::of(&engine, ABOUT.tested).map(|one| numbers(&one.version)).unwrap_or_default();
        if version < OLDEST.to_vec() {
            return Ok(Plan::blocked("This app can only make assets for Unreal 5.4 and newer."));
        }
        let mut plan = Plan::default();
        let Some(growth) = Growth::of(item, &asset, options, &mut plan)? else { return Ok(plan) };
        let (target, earlier) = names.folder(&format!("{CONTENT}/{HOME}"), &tidy(asset.name));
        plan.step(&target, Make::Grown(Box::new(Growth { folder: target.path.clone(), earlier, ..growth })));
        Ok(plan)
    }

    fn open(&self, program: &Path, project: &Path) -> Command {
        let mut command = Command::new(program);
        command.arg(uproject(project).unwrap_or_else(|| project.into()));
        command
    }
}

/// Names in Unreal have no spaces, and few other signs.
fn tidy(name: &str) -> String {
    let fits = |letter: char| letter.is_ascii_alphanumeric() || matches!(letter, '_' | '-');
    name.chars().map(|letter| if fits(letter) { letter } else { '_' }).collect()
}

/// The file that Unreal gets.
#[derive(Debug, Clone)]
enum Source {
    None,
    /// With the pictures that it names next to it.
    File { make: Box<Make>, name: String, beside: Vec<(String, PathBuf)> },
}

/// The files of an asset, by their names, or what went wrong.
type Made = std::result::Result<Vec<(String, PathBuf)>, String>;

/// Assets that Unreal makes out of one of ours. How many files that are, only it knows.
#[derive(Debug, Clone)]
pub struct Growth {
    job: Value,
    textures: Vec<Make>,
    source: Source,
    /// Below the project.
    folder: String,
    /// Files of the last import, which may be replaced.
    earlier: Vec<String>,
    /// The files below the folder, or what went wrong.
    made: Arc<OnceLock<Made>>,
}

impl Growth {
    fn of(item: &Item, asset: &Asset, options: &Options, plan: &mut Plan) -> Result<Option<Self>> {
        let new = |job: Value, textures: Vec<Make>, source: Source| {
            Some(Self { job, textures, source, folder: String::new(), earlier: Vec::new(), made: Arc::default() })
        };
        let options = &Options { depth: 0.0, ..options.clone() };
        if !item.details.textures.is_empty() {
            asset.say_missing(plan);
            if item.details.textures.iter().any(|map| map.map == asset_library_core::maps::Map::Height) {
                plan.info("The height map is left out.");
            }
            let (described, textures) = looks(&[Look::of_material(asset, options)], Green::Down, options, plan);
            return Ok(new(json!({ "kind": "material", "name": asset.name, "looks": described }), textures, Source::None));
        }
        let Some(format) = asset.format else {
            *plan = Plan::blocked("This format is not known.");
            return Ok(None);
        };
        let ending = format!(".{}", format.endings[0]);
        let file = |make: Make, ending: &str| Source::File {
            make: Box::new(make),
            name: format!("{}{ending}", tidy(asset.name)),
            beside: Vec::new(),
        };
        let copy = || file(Make::Copy(asset.main.clone()), &ending);
        Ok(match format.family {
            _ if MODELS.contains(&format.id) || opens(format) => {
                let Some(source) = model(item, asset, format, options, plan)? else { return Ok(None) };
                let (described, textures) = looks(&item.looks, Green::Down, options, plan);
                new(json!({ "kind": "model", "name": asset.name, "looks": described }), textures, source)
            }
            Family::Picture if item.details.asset.kind == Kind::Hdri.key() && PICTURES.contains(&format.id) => {
                asset.say_stretched(plan);
                plan.info(match format.id {
                    "hdr" => "It becomes a cube map, for a Sky Light or an HDRI Backdrop.",
                    _ => "Unreal only makes cube maps of HDR files. This becomes a flat picture.",
                });
                new(json!({ "kind": "file", "name": asset.name }), Vec::new(), copy())
            }
            Family::Picture if format.is_drawn() => {
                let job = json!({ "kind": "picture", "name": asset.name, "isColor": !asset.is_data() });
                let (make, ending) = asset.ready_picture(&PICTURES, options, plan);
                new(job, Vec::new(), file(make, &ending))
            }
            Family::Audio if SOUNDS.contains(&format.id) => {
                new(json!({ "kind": "file", "name": asset.name }), Vec::new(), copy())
            }
            _ => {
                *plan = Plan::blocked(format!("Unreal cannot read {} files.", format.label));
                None
            }
        })
    }

    pub fn name(&self) -> &str {
        self.job["name"].as_str().unwrap_or_default()
    }

    /// What Blender has to do before.
    pub fn conversion(&self) -> Option<&Conversion> {
        match &self.source {
            Source::File { make, .. } => match make.as_ref() {
                Make::Converted(conversion) => Some(conversion),
                _ => None,
            },
            Source::None => None,
        }
    }

    /// Everything that Unreal needs, in a folder. `None` for the place where it will be.
    fn prepare(&self, folder: &Path) -> Result<Value> {
        let mut job = paint(&self.job, &self.textures, folder)?;
        if let Source::File { make, name, beside } = &self.source {
            let file = folder.join(name);
            write(make, &file)?;
            for (name, from) in beside {
                std::fs::copy(from, folder.join(name)).map_err(|error| Error::file("copy", from, error))?;
            }
            job["from"] = json!(file);
        }
        job["folder"] = json!(self.folder.trim_end_matches('/').replacen(CONTENT, "/Game", 1));
        Ok(job)
    }

    /// One step for each file, now that they are there.
    pub fn steps(&self) -> Result<Vec<Step>> {
        let files = match self.made.get() {
            Some(Ok(files)) => files,
            Some(Err(why)) => return Err(Error::File(why.clone())),
            None => return Err(Error::Invalid("Unreal did not get to this asset.".into())),
        };
        let step = |(name, from): &(String, PathBuf)| {
            let path = format!("{}{name}", self.folder);
            let replaces = self.earlier.contains(&path);
            Step { make: Make::Copy(from.clone()), target: Target { slot: name.clone(), path, replaces } }
        };
        Ok(files.iter().map(step).collect())
    }
}

fn model(item: &Item, asset: &Asset, format: &Format, options: &Options, plan: &mut Plan) -> Result<Option<Source>> {
    let name = |ending: &str| format!("{}{ending}", tidy(asset.name));
    let is_gltf = ["glb", "gltf"].contains(&format.id);
    if is_gltf {
        let document = Document::read(&asset.main)?;
        let (data, pictures) = document.missing(&item.links);
        if !data.is_empty() {
            *plan = Plan::blocked(format!("A part of the model is missing: {}", data.join(", ")));
            return Ok(None);
        }
        if !pictures.is_empty() {
            plan.loss(format!("Textures are missing, and stay white: {}", pictures.join(", ")));
        }
        let pack = Pack { from: asset.main.clone(), links: item.links.clone() };
        let make = if document.needs_packing() { Make::Glb(pack) } else { Make::Copy(asset.main.clone()) };
        return Ok(Some(Source::File { make: Box::new(make), name: name(".glb"), beside: Vec::new() }));
    }
    if MODELS.contains(&format.id) {
        let beside = if item.looks.is_empty() { pictures_of(item).into_iter().collect() } else { Vec::new() };
        let make = Box::new(Make::Copy(asset.main.clone()));
        return Ok(Some(Source::File { make, name: name(&format!(".{}", format.id)), beside }));
    }
    if !options.blender {
        *plan = Plan::blocked(format!(
            "Unreal does not read {} files. With Blender on this computer, the app can convert them.",
            format.label
        ));
        return Ok(None);
    }
    plan.info(format!("Blender turns {} into glTF first.", format.label));
    let make = Box::new(Make::Converted(Box::new(Conversion::plain(item, asset, ".glb", true))));
    Ok(Some(Source::File { make, name: name(".glb"), beside: Vec::new() }))
}

/// Lets Unreal make all of these, in an empty project in `folder`. Those that it cannot
/// make say so when they are needed. `false` if it was stopped.
pub fn grow(
    editor: &Path,
    all: &[&Growth],
    folder: &Path,
    stop: &AtomicBool,
    on_start: &mut dyn FnMut(usize),
) -> Result<bool> {
    let problem = |error: std::io::Error| Error::file("write", folder, error);
    let project = folder.join("Kiln");
    std::fs::create_dir_all(project.join(CONTENT)).map_err(problem)?;
    let settings = json!({ "FileVersion": 3, "Plugins": [{ "Name": "PythonScriptPlugin", "Enabled": true }] });
    let (file, script) = (project.join("Kiln.uproject"), project.join("make.py"));
    std::fs::write(&file, settings.to_string()).map_err(problem)?;
    std::fs::write(&script, SCRIPT).map_err(problem)?;
    let fail = |index: usize, why: &str| drop(all[index].made.set(Err(format!("Unreal could not make it: {why}"))));
    let mut jobs = Vec::new();
    for (index, growth) in all.iter().enumerate() {
        match growth.prepare(&folder.join(format!("source{index}"))) {
            Ok(job) => jobs.push((index, job)),
            Err(error) => fail(index, &error.to_string()),
        }
    }
    let command = || {
        let mut command = Command::new(editor.with_file_name(WORKER));
        command.arg(&file).arg("-run=pythonscript").arg(format!("-script={}", script.display()));
        command.args(["-unattended", "-nullrhi", "-nosplash", "-nosound", "-stdout"]);
        command
    };
    work_off(editor, &command, jobs, &project.join("jobs.json"), stop, on_start, &mut |index, end| match end {
        Err(why) => fail(index, &why),
        Ok(_) => {
            let own = project.join(&all[index].folder);
            let files: Vec<(String, PathBuf)> = walk(&own)
                .into_iter()
                .filter_map(|path| Some((path.strip_prefix(&own).ok()?.to_string_lossy().replace('\\', "/"), path)))
                .collect();
            match files.is_empty() {
                true => fail(index, "it wrote nothing"),
                false => drop(all[index].made.set(Ok(files))),
            }
        }
    })
}

/// All files in a folder and in those below it.
fn walk(folder: &Path) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path());
    let mut all: Vec<PathBuf> = entries.flat_map(|path| if path.is_dir() { walk(&path) } else { vec![path] }).collect();
    all.sort();
    all
}
