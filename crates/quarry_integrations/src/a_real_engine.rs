//! A Real Engine. A project is a folder with a `project.ron`, and an asset is a file in
//! it. What is known about the engine, and from where, is in `docs/a-real-engine.md`.
//!
//! Only the folders `images`, `models`, `materials` and `sounds` are written to.

use std::path::{Path, PathBuf};
use std::process::Command;

use quarry_core::formats::{Family, Format, Kind};
use quarry_core::maps::{Channel, Map};
use quarry_core::{Error, Result};
use serde::Deserialize;

use crate::gltf::{Document, Pack};
use crate::installed::{known_folder, listed, newest_first, Installation};
use crate::pictures::{Fill, Green, Recipe};
use crate::plan::{Make, Names, Plan};
use crate::textures::{Asset, Surfaces};
use crate::{About, Found, Item, Options, Program, Transparency};

pub struct ARealEngine;

static ABOUT: About = About {
    id: "aRealEngine",
    name: "A Real Engine",
    tested: "0.6",
    project: "A folder with a project.ron in it",
};

/// How Windows lists it, going by its installer.
const LISTED: &str = "{994E010A-CE74-4763-9A1A-8320861F4D9A}_is1";
const EDITOR: &str = "real_editor.exe";
const PROJECT: &str = "project.ron";
/// All that the engine's glTF reader knows. It refuses files that need any other.
const EXTENSIONS: [&str; 5] = [
    "KHR_materials_emissive_strength",
    "KHR_materials_pbrSpecularGlossiness",
    "KHR_materials_transmission",
    "KHR_materials_unlit",
    "KHR_texture_transform",
];
/// Wider skies only take memory. They are seen from inside, a part at a time.
const WIDEST_SKY: u32 = 8192;
/// Of a surface without a map that says it.
const USUAL_ROUGHNESS: f32 = 0.8;

impl Program for ARealEngine {
    fn about(&self) -> &'static About {
        &ABOUT
    }

    fn installations(&self) -> Vec<Installation> {
        let usual = known_folder("LOCALAPPDATA").map(|folder| folder.join("Programs/A Real Engine"));
        let folders = listed(|key, _| key == LISTED).into_iter().chain(usual);
        newest_first(folders.map(|folder| folder.join(EDITOR)), ABOUT.tested)
    }

    /// The hub of the engine keeps this list. It is not documented, so it may be missing
    /// or look different one day.
    fn recent(&self) -> Vec<PathBuf> {
        let file = known_folder("APPDATA").map(|folder| folder.join("RealEngine/recent.ron"));
        let text = file.and_then(|file| std::fs::read_to_string(file).ok());
        text.and_then(|text| ron::from_str(&text).ok()).unwrap_or_default()
    }

    fn project(&self, path: &Path) -> Result<Found> {
        #[derive(Deserialize)]
        struct Settings {
            #[serde(default)]
            name: String,
        }
        let folder = if path.ends_with(PROJECT) { path.parent().unwrap_or(path) } else { path };
        let text = std::fs::read_to_string(folder.join(PROJECT)).map_err(|_| {
            Error::Invalid(format!("{} is no project of A Real Engine. There is no {PROJECT} in it.", folder.display()))
        })?;
        let name = ron::from_str::<Settings>(&text).map(|settings| settings.name).unwrap_or_default();
        let folder_name = || folder.file_name().map_or_else(|| "Game".into(), |name| name.to_string_lossy().into_owned());
        let name = if name.trim().is_empty() { folder_name() } else { name };
        Ok(Found { path: folder.into(), name })
    }

    fn plan(&self, item: &Item, options: &Options, names: &mut Names) -> Result<Plan> {
        let asset = Asset::of(item);
        if let Some(plan) = asset.unusable() {
            return Ok(plan);
        }
        if !item.details.textures.is_empty() {
            return material(&asset, options, names);
        }
        let Some(format) = asset.format else { return Ok(Plan::blocked("This format is not known.")) };
        match format.family {
            _ if ["glb", "gltf"].contains(&format.id) => model(item, &asset, names),
            Family::Model | Family::Scene => Ok(Plan::blocked(format!(
                "A Real Engine only reads glTF models, and this is {}.",
                format.label
            ))),
            Family::Picture if format.id == "ktx2" => {
                Ok(Plan::blocked("Quarry cannot convert KTX2 pictures, and the engine cannot read them."))
            }
            Family::Picture if item.details.asset.kind == Kind::Hdri.key() => Ok(sky(item, &asset, options, names)),
            Family::Picture => Ok(picture(&asset, format, options, names)),
            Family::Audio => Ok(sound(&asset, format, names)),
            _ => Ok(Plan::blocked(format!("A Real Engine has no use for {} files.", format.label))),
        }
    }

    fn open(&self, program: &Path, project: &Path) -> Command {
        let mut command = Command::new(program);
        command.arg(project);
        command
    }
}

fn model(item: &Item, asset: &Asset, names: &mut Names) -> Result<Plan> {
    let mut plan = Plan::default();
    let document = Document::read(&asset.main)?;
    if !document.version().starts_with('2') {
        return Ok(Plan::blocked(format!("This is glTF {}. The engine reads version 2.0.", document.version())));
    }
    if !document.has("scenes") {
        return Ok(Plan::blocked("The file has no scene in it, and the engine needs one."));
    }
    // Quarry turns WebP pictures into PNG files itself.
    let unknown = |name: &&str| !EXTENSIONS.contains(name) && *name != "EXT_texture_webp";
    if let Some(name) = document.required().into_iter().find(unknown) {
        let what = match name {
            "KHR_draco_mesh_compression" => "Its meshes are compressed with Draco",
            "EXT_meshopt_compression" | "KHR_meshopt_compression" => "Its meshes are compressed with meshopt",
            "KHR_texture_basisu" => "Its textures are compressed as KTX2",
            _ => "It needs something",
        };
        return Ok(Plan::blocked(format!(
            "{what}, which the engine does not read ({name}). Export the model without it."
        )));
    }
    let (data, pictures) = document.missing(&item.links);
    if !data.is_empty() {
        return Ok(Plan::blocked(format!("A part of the model is missing: {}", data.join(", "))));
    }
    if !pictures.is_empty() {
        plan.loss(format!("Textures are missing, and stay white: {}", pictures.join(", ")));
    }
    if document.has_shape_keys() {
        plan.loss("The engine does not read shape keys.");
    }
    let used = document.used();
    if used.contains(&"KHR_lights_punctual") || document.has("cameras") {
        plan.loss("Lights and cameras of the file are left out.");
    }
    if document.mixes_coordinates() {
        plan.loss("Some maps lie on other texture coordinates than the color. The engine leaves those maps out.");
    }
    if used.contains(&"KHR_materials_transmission") {
        plan.loss("Glass is only hinted at.");
    }
    let target = names.take("model", "models", asset.name, ".glb");
    if document.needs_packing() {
        plan.step(&target, Make::Glb(Pack { from: asset.main.clone(), links: item.links.clone() }));
    } else {
        plan.step(&target, Make::Copy(asset.main.clone()));
    }
    Ok(plan)
}

/// The ending that a picture keeps if it can go into the engine as it is.
fn as_is(file: &Path, size: Option<u32>, options: &Options) -> Option<&'static str> {
    let fits = match (size, options.largest) {
        (Some(size), Some(largest)) => size <= largest,
        (None, Some(_)) => false,
        (_, None) => true,
    };
    let format = Format::of(&file.to_string_lossy())?;
    match format.id {
        "png" if fits => Some(".png"),
        "jpg" if fits => Some(".jpg"),
        _ => None,
    }
}

fn picture(asset: &Asset, format: &Format, options: &Options, names: &mut Names) -> Plan {
    let mut plan = Plan::default();
    match as_is(&asset.main, asset.longest, options) {
        Some(ending) => {
            let target = names.take("picture", "images", asset.name, ending);
            plan.step(&target, Make::Copy(asset.main.clone()));
        }
        None => {
            if !["png", "jpg"].contains(&format.id) {
                plan.info(format!("{} becomes PNG.", format.label));
            }
            let mut recipe = Recipe::same(&asset.main, !asset.is_data(), options.largest);
            recipe.alpha = Some(Fill::from(&asset.main, Channel::Alpha));
            let target = names.take("picture", "images", asset.name, ".png");
            plan.step(&target, Make::Picture(recipe));
        }
    }
    plan
}

fn sky(item: &Item, asset: &Asset, options: &Options, names: &mut Names) -> Plan {
    let mut plan = Plan::default();
    if let (Some(width), Some(height)) = (item.details.asset.width, item.details.asset.height) {
        if width != height * 2 {
            plan.loss("It is not twice as wide as high, so the sky will look stretched.");
        }
    }
    let largest = options.largest.unwrap_or(WIDEST_SKY).min(WIDEST_SKY);
    let target = match as_is(&asset.main, asset.longest, options) {
        Some(ending) => {
            let target = names.take("sky", "images", asset.name, ending);
            plan.step(&target, Make::Copy(asset.main.clone()));
            target
        }
        None => {
            plan.loss("The engine reads no HDR pictures. It becomes a JPEG, so the sun in it lights less strongly.");
            let target = names.take("sky", "images", asset.name, ".jpg");
            plan.step(&target, Make::Developed { from: asset.main.clone(), largest });
            target
        }
    };
    plan.info(format!("To use it, choose {} as the Picture of the sky of a scene.", target.path));
    plan
}

fn sound(asset: &Asset, format: &Format, names: &mut Names) -> Plan {
    let ending = match format.id {
        "wav" => ".wav",
        "mp3" => ".mp3",
        "flac" => ".flac",
        "ogg" if asset.main.extension().is_some_and(|ending| ending.eq_ignore_ascii_case("ogg")) => ".ogg",
        _ => return Plan::blocked("The engine plays WAV, Ogg Vorbis, MP3 and FLAC."),
    };
    let mut plan = Plan::default();
    plan.step(&names.take("sound", "sounds", asset.name, ending), Make::Copy(asset.main.clone()));
    plan
}

/// Text inside of a RON file.
fn quoted(text: &str) -> String {
    ron::to_string(text).unwrap_or_default()
}

fn material(asset: &Asset, options: &Options, names: &mut Names) -> Result<Plan> {
    let mut plan = Plan::default();
    let maps = Surfaces::of(asset, &mut plan);
    let mut fields: Vec<String> = Vec::new();
    let mut params = [0.0, USUAL_ROUGHNESS, 1.0, 1.0];
    let mut transparency = "None";

    let name_of = |suffix: &str| format!("{}{suffix}", asset.name);
    match (&maps.color, &maps.opacity) {
        (Some(color), None) => {
            let copy = as_is(color.file, color.longest, options);
            let target = names.take("color", "images", asset.name, copy.unwrap_or(".png"));
            plan.step(&target, match copy {
                Some(_) => Make::Copy(color.file.into()),
                None => Make::Picture(Recipe::same(color.file, true, options.largest)),
            });
            fields.push(format!("texture: Some({})", quoted(&target.path)));
        }
        (color, Some(opacity)) => {
            let mut recipe = match color {
                Some(color) => Recipe::same(color.file, true, options.largest),
                None => Recipe {
                    channels: [Fill::Value(255), Fill::Value(255), Fill::Value(255)],
                    alpha: None,
                    is_color: true,
                    largest: options.largest,
                },
            };
            recipe.alpha = Some(opacity.fill());
            let target = names.take("color", "images", asset.name, ".png");
            plan.step(&target, Make::Picture(recipe));
            plan.info("The opacity map goes into the color texture.");
            fields.push(format!("texture: Some({})", quoted(&target.path)));
            transparency = match options.transparency {
                Transparency::Holes => "Cutout(0.5)",
                Transparency::Glass => "Blend",
            };
        }
        (None, None) => {}
    }

    if let Some(normal) = &maps.normal {
        let down = maps.green(options, &mut plan) == Green::Down;
        let copy = as_is(normal.file, normal.longest, options).filter(|_| !down);
        let target = names.take("normal", "images", &name_of("_normal"), copy.unwrap_or(".png"));
        plan.step(&target, match copy {
            Some(_) => Make::Copy(normal.file.into()),
            None if down => Make::Picture(Recipe::flipped(normal.file, options.largest)),
            None => Make::Picture(Recipe::same(normal.file, false, options.largest)),
        });
        fields.push(format!("normal_texture: Some({})", quoted(&target.path)));
    }

    // Occlusion, roughness and metal in red, green and blue.
    if let Some(recipe) = maps.packed(options.largest) {
        if maps.metallic.is_some() {
            params[0] = 1.0;
        }
        if maps.roughness.is_some() {
            params[1] = 1.0;
        }
        let ready = maps.ready_as(Map::Orm).and_then(|map| Some((map, as_is(map.file, map.longest, options)?)));
        let target = names.take("surface", "images", &name_of("_surface"), ready.map_or(".png", |(_, ending)| ending));
        plan.step(&target, match ready {
            Some((map, _)) => Make::Copy(map.file.into()),
            None => Make::Picture(recipe),
        });
        if ready.is_none() {
            plan.info("Occlusion, roughness and metal go into one texture.");
        }
        fields.push(format!("surface_texture: Some({})", quoted(&target.path)));
    }

    if let Some(height) = &maps.height {
        if options.depth > 0.0 {
            let copy = as_is(height.file, height.longest, options).filter(|_| height.channel == Channel::All);
            let target = names.take("height", "images", &name_of("_height"), copy.unwrap_or(".png"));
            plan.step(&target, match copy {
                Some(_) => Make::Copy(height.file.into()),
                None => Make::Picture(height.gray(options.largest)),
            });
            fields.push(format!("height_texture: Some({})", quoted(&target.path)));
            fields.push(format!("// The second number is the depth of the heights in meters.\n    extra: (0, {}, 0, 0)", options.depth));
        } else {
            plan.info("The height map is left out, because its depth is 0.");
        }
    }

    if let Some(emission) = &maps.emission {
        let copy = as_is(emission.file, emission.longest, options);
        let target = names.take("emission", "images", &name_of("_emission"), copy.unwrap_or(".png"));
        plan.step(&target, match copy {
            Some(_) => Make::Copy(emission.file.into()),
            None => Make::Picture(Recipe::same(emission.file, true, options.largest)),
        });
        fields.push(format!("emissive: (1, 1, 1),\n    emissive_texture: Some({})", quoted(&target.path)));
    }

    if maps.specular {
        plan.loss("The engine knows no specular maps, so that one is left out.");
    }
    let [metallic, roughness, normal, occlusion] = params;
    let text = format!(
        "(\n    color: (1, 1, 1, 1),\n    // Metallic, roughness, strength of the normal map and of the occlusion.\n    \
         params: ({metallic}, {roughness}, {normal}, {occlusion}),\n    {},\n    transparency: {transparency},\n)\n",
        fields.join(",\n    ")
    );
    let target = names.take("material", "materials", asset.name, ".material.ron");
    plan.step(&target, Make::Text(text));
    Ok(plan)
}
