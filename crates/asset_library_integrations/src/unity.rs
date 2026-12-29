//! Unity. A project is a folder with `Assets` in it, and an asset is a file there. Unity
//! has its own format for materials, so a small script in the project makes them, with
//! what Unity documents for scripts. It is in `scripts/AssetLibraryImporter.cs`.

use std::path::{Path, PathBuf};
use std::process::Command;

use asset_library_core::formats::{Family, Format, Kind};
use asset_library_core::{Error, Result};
use serde_json::{json, Value};

use crate::convert::{opens, pictures_of, Conversion};
use crate::installed::{known_folder, newest_first, numbers, settings_folder, Installation};
use crate::pictures::{Fill, Green, Recipe};
use crate::plan::{Make, Names, Plan};
use crate::textures::{Asset, Look, Surfaces};
use crate::{About, Found, Helper, Item, Options, Program};

pub struct Unity;

static ABOUT: About = About {
    id: "unity",
    name: "Unity",
    tested: "6000.3",
    project: Some("A folder with Assets and ProjectSettings in it"),
    after: Some("Unity makes the materials as soon as its window is in front. That can take a moment."),
};

const EXE: &str = if cfg!(windows) { "Editor/Unity.exe" } else { "Editor/Unity" };
/// The folder in which the hub keeps its settings.
const HUB: &str = if cfg!(windows) { "UnityHub" } else { "unityhub" };
const VERSION: &str = "ProjectSettings/ProjectVersion.txt";
const ASSETS: &str = "Assets";
/// Of a surface without a map that says it.
const USUAL_ROUGHNESS: f64 = 0.8;

/// Pictures that Unity reads itself.
const PICTURES: [&str; 10] = ["png", "jpg", "tga", "tiff", "psd", "exr", "hdr", "bmp", "gif", "dds"];
const SOUNDS: [&str; 4] = ["wav", "ogg", "mp3", "aiff"];
const MODELS: [&str; 3] = ["fbx", "obj", "dae"];

/// The version of the editor that a project was last open in.
fn version_of(project: &Path) -> Option<String> {
    let text = std::fs::read_to_string(project.join(VERSION)).ok()?;
    let version = text.lines().find_map(|line| line.strip_prefix("m_EditorVersion:"))?;
    Some(version.trim().into())
}

/// Whether the project counts with linear colors. Unity takes the colors in the points of
/// a model as they are, so they have to be written that way.
fn is_linear(project: &Path) -> bool {
    let settings = std::fs::read_to_string(project.join("ProjectSettings/ProjectSettings.asset"));
    settings.is_ok_and(|text| text.lines().any(|line| line.trim() == "m_ActiveColorSpace: 1"))
}

fn has_hdrp(project: &Path) -> bool {
    let packages = std::fs::read_to_string(project.join("Packages/manifest.json"));
    packages.is_ok_and(|text| text.contains("com.unity.render-pipelines.high-definition\""))
}

/// Where the hub puts editors, and where the user told it to.
fn editors() -> Vec<PathBuf> {
    let usual = known_folder(if cfg!(windows) { "ProgramFiles" } else { "HOME" }).map(|folder| folder.join("Unity/Hub/Editor"));
    let own = settings_folder().and_then(|folder| {
        let text = std::fs::read_to_string(folder.join(HUB).join("secondaryInstallPath.json")).ok()?;
        serde_json::from_str::<PathBuf>(&text).ok().filter(|path| path.is_absolute())
    });
    let folders = usual.into_iter().chain(own).filter_map(|folder| std::fs::read_dir(folder).ok());
    folders.flatten().flatten().map(|entry| entry.path().join(EXE)).collect()
}

impl Program for Unity {
    fn about(&self) -> &'static About {
        &ABOUT
    }

    fn installations(&self) -> Vec<Installation> {
        newest_first(editors(), ABOUT.tested)
    }

    /// The list of the hub. It is not documented, so it may look different one day.
    fn recent(&self) -> Vec<PathBuf> {
        let file = settings_folder().map(|folder| folder.join(HUB).join("projects-v1.json"));
        let text = file.and_then(|file| std::fs::read_to_string(file).ok());
        let list = text.and_then(|text| serde_json::from_str::<Value>(&text).ok());
        let Some(projects) = list.as_ref().and_then(|list| list["data"].as_object()) else { return Vec::new() };
        let mut projects: Vec<_> = projects
            .iter()
            .map(|(path, about)| (about["lastModified"].as_i64().unwrap_or(0), PathBuf::from(path)))
            .collect();
        projects.sort_by(|one, other| other.cmp(one));
        projects.into_iter().map(|(_, path)| path).collect()
    }

    fn project(&self, path: &Path) -> Result<Found> {
        let folder = if path.ends_with(ASSETS) { path.parent().unwrap_or(path) } else { path };
        if !folder.join(ASSETS).is_dir() || !folder.join(VERSION).is_file() {
            return Err(Error::Invalid(format!(
                "{} is no project of Unity. It needs the folder {ASSETS} and the file {VERSION}.",
                folder.display()
            )));
        }
        let name = folder.file_name().map_or_else(|| "Game".into(), |name| name.to_string_lossy().into_owned());
        Ok(Found { path: folder.into(), name })
    }

    /// Another version would change the project for good, so only its own will do.
    fn installation_for(&self, project: &Path, chosen: Option<PathBuf>) -> Result<PathBuf> {
        let version = version_of(project).ok_or_else(|| Error::Invalid("The project does not say its version.".into()))?;
        // The hub names folders after the versions. By hand, there is only the program itself.
        let is_named = |path: &PathBuf| path.components().any(|part| part.as_os_str() == version.as_str());
        let is_same = |path: &PathBuf| {
            Installation::of(path, ABOUT.tested).is_some_and(|one| numbers(&one.version) == numbers(&version))
        };
        let own = editors().into_iter().filter(|path| path.is_file()).find(is_named).or_else(|| chosen.filter(is_same));
        own.ok_or_else(|| {
            Error::NotFound(format!("The project was made with Unity {version}, which was not found on this computer."))
        })
    }

    fn unpacks(&self) -> bool {
        true
    }

    fn helper(&self) -> Option<Helper> {
        Some(Helper {
            path: "Assets/AssetLibrary/Editor/AssetLibraryImporter.cs",
            text: include_str!("../scripts/AssetLibraryImporter.cs"),
        })
    }

    fn plan(&self, item: &Item, options: &Options, names: &mut Names) -> Result<Plan> {
        let asset = Asset::of(item);
        if let Some(plan) = asset.unusable() {
            return Ok(plan);
        }
        if !item.details.textures.is_empty() {
            let mut plan = Plan::default();
            asset.say_missing(&mut plan);
            let look = Look::of_material(&asset, options);
            let described = describe(&look, asset.name, options, names, &mut plan);
            write_description(&asset, "Assets/Materials", json!({ "materials": [described] }), names, &mut plan);
            return Ok(plan);
        }
        let Some(format) = asset.format else { return Ok(Plan::blocked("This format is not known.")) };
        match format.family {
            _ if MODELS.contains(&format.id) || opens(format) => Ok(model(item, &asset, format, options, names)),
            Family::Picture if format.id == "ktx2" => Ok(Plan::blocked("Neither the app nor Unity can read KTX2 pictures.")),
            Family::Picture if item.details.asset.kind == Kind::Hdri.key() => Ok(sky(&asset, format, names)),
            Family::Picture => Ok(picture(&asset, options, names)),
            Family::Audio if SOUNDS.contains(&format.id) => {
                let mut plan = Plan::default();
                let ending = format!(".{}", format.endings[0]);
                plan.step(&names.take("sound", "Assets/Sounds", asset.name, &ending), Make::Copy(asset.main.clone()));
                Ok(plan)
            }
            _ => Ok(Plan::blocked(format!("Unity cannot read {} files.", format.label))),
        }
    }

    fn open(&self, program: &Path, project: &Path) -> Command {
        let mut command = Command::new(program);
        command.arg("-projectPath").arg(project);
        command
    }
}

fn model(item: &Item, asset: &Asset, format: &Format, options: &Options, names: &mut Names) -> Plan {
    let is_read = MODELS.contains(&format.id);
    if !is_read && !options.blender {
        return Plan::blocked(format!(
            "Unity does not read {} files. With Blender on this computer, the app can convert them.",
            format.label
        ));
    }
    let mut plan = Plan::default();
    let folder = "Assets/Models";
    let ending = if is_read { format!(".{}", format.id) } else { ".fbx".into() };
    let target = names.take("model", folder, asset.name, &ending);
    if is_read {
        plan.step(&target, Make::Copy(asset.main.clone()));
        if item.looks.is_empty() {
            // Unity looks for the pictures that a model names in such a folder next to it.
            for (name, file) in pictures_of(item) {
                let beside = target.path.rsplit_once('/').map_or(folder, |(folder, _)| folder);
                names.beside(&mut plan, format!("picture {name}"), &format!("{beside}/Textures/{name}"), file);
            }
        }
    } else {
        plan.info(format!("Blender turns {} into FBX.", format.label));
        if item.looks.is_empty() {
            plan.info("Unity takes colors and normal maps out of the FBX. Other maps may need a hand.");
        }
        if item.looks.iter().any(|look| look.painted) && has_hdrp(names.project()) {
            plan.loss("The colors in the points of the model do not show with HDRP.");
        }
        let mut conversion = Conversion::plain(item, asset, ".fbx", item.looks.is_empty());
        conversion.job["linear"] = json!(is_linear(names.project()));
        plan.step(&target, Make::Converted(Box::new(conversion)));
    }
    if !item.looks.is_empty() || !is_read {
        let materials: Vec<Value> = item
            .looks
            .iter()
            .map(|look| describe(look, &format!("{}_{}", asset.name, look.name), options, names, &mut plan))
            .collect();
        let all = json!({ "model": target.path, "converted": !is_read, "materials": materials });
        write_description(asset, &format!("Assets/Materials/{}", asset.name), all, names, &mut plan);
    }
    plan
}

/// A material in the words of the script, and steps for its textures.
fn describe(look: &Look, name: &str, options: &Options, names: &mut Names, plan: &mut Plan) -> Value {
    let mut said = Plan::default();
    let maps = Surfaces::of(&look.textures, &mut said);
    let roughness = look.roughness.unwrap_or(USUAL_ROUGHNESS);
    let ready = [
        ("color", maps.ready_color(options)),
        ("normal", maps.ready_normal(Green::Up, options, &mut said)),
        ("mask", mask(&maps, look, options)),
        ("emission", maps.ready_emission(options)),
        ("height", maps.ready_height(options).filter(|_| options.depth > 0.0)),
    ];
    if maps.specular {
        said.loss("The specular map is left out.");
    }
    plan.say_once(said);
    let glow = look.emission.unwrap_or(if maps.emission.is_some() { [1.0; 3] } else { [0.0; 3] });
    let mut described = json!({
        "name": look.name,
        "tint": look.color.unwrap_or([1.0; 4]),
        "glow": glow,
        "metallic": look.metallic.unwrap_or(0.0),
        "smoothness": 1.0 - roughness,
        "cutoff": look.cutoff.unwrap_or(-1.0),
        "transparent": look.transparent,
        "painted": look.painted,
        "scale": look.scale.unwrap_or([1.0; 2]),
        "depth": options.depth,
    });
    for (map, ready) in ready {
        if let Some(ready) = ready {
            let path = names.texture(plan, format!("{map} {}", look.name), "Assets/Textures", &format!("{name}_{map}"), ready);
            described[map] = json!(path);
        }
    }
    described
}

/// Metal, occlusion and smoothness as the shaders of all three pipelines want them.
fn mask(maps: &Surfaces, look: &Look, options: &Options) -> Option<crate::textures::Ready> {
    let number = |value: f64| Fill::Value((value.clamp(0.0, 1.0) * 255.0).round() as u8);
    [maps.metallic, maps.roughness, maps.occlusion].iter().any(Option::is_some).then(|| {
        let smooth = match maps.roughness {
            Some(part) => Fill::From { file: part.file.into(), channel: part.channel, invert: !part.invert },
            None => number(1.0 - look.roughness.unwrap_or(USUAL_ROUGHNESS)),
        };
        crate::textures::Ready::png(Recipe {
            channels: [
                maps.metallic.map_or_else(|| number(look.metallic.unwrap_or(0.0)), |part| part.fill()),
                maps.occlusion.map_or(Fill::Value(255), |part| part.fill()),
                Fill::Value(255),
            ],
            alpha: Some(smooth),
            is_color: false,
            largest: options.largest,
        })
    })
}

fn write_description(asset: &Asset, folder: &str, all: Value, names: &mut Names, plan: &mut Plan) {
    let target = names.take("description", folder, asset.name, ".assetlibrary.json");
    plan.step(&target, Make::Text(format!("{all:#}\n")));
}

fn picture(asset: &Asset, options: &Options, names: &mut Names) -> Plan {
    let mut plan = Plan::default();
    let (make, ending) = asset.ready_picture(&PICTURES, options, &mut plan);
    plan.step(&names.take("picture", "Assets/Textures", asset.name, &ending), make);
    plan
}

fn sky(asset: &Asset, format: &Format, names: &mut Names) -> Plan {
    if !PICTURES.contains(&format.id) {
        return Plan::blocked(format!("Unity cannot read {} files.", format.label));
    }
    let mut plan = Plan::default();
    let target = names.take("picture", "Assets/Skies", asset.name, &format!(".{}", format.endings[0]));
    plan.step(&target, Make::Copy(asset.main.clone()));
    asset.say_stretched(&mut plan);
    plan.info("It becomes the material of a sky, for Lighting, Environment. HDRP takes the picture in a volume instead.");
    write_description(asset, "Assets/Skies", json!({ "sky": target.path }), names, &mut plan);
    plan
}
