//! What all programs want to know about the files of an asset, and about the maps of a
//! material, whichever way they are packed.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use quarry_core::assets::join;
use quarry_core::formats::Format;
use quarry_core::maps::{guess, Channel, Map};
use quarry_core::milliseconds;
use quarry_core::pictures::open;
use rayon::prelude::*;

use crate::pictures::{green, Fill, Green, Recipe};
use crate::plan::Plan;
use crate::{Item, Normals, Options};

/// The files of an asset with full paths.
pub struct Asset<'a> {
    pub name: &'a str,
    pub main: PathBuf,
    pub format: Option<&'static Format>,
    /// The longer side of the main file, if it is a picture.
    pub longest: Option<u32>,
    textures: Vec<(Map, PathBuf, Option<u32>)>,
    item: &'a Item,
}

fn longest(width: Option<u32>, height: Option<u32>) -> Option<u32> {
    Some(width?.max(height?))
}

impl<'a> Asset<'a> {
    pub fn of(item: &'a Item) -> Self {
        let details = &item.details;
        let present = details.textures.iter().filter(|map| !map.missing);
        Self {
            name: &details.asset.name,
            main: PathBuf::from(&details.full_path),
            format: Format::from_id(&details.asset.format),
            longest: longest(details.asset.width, details.asset.height),
            textures: present
                .map(|map| (map.map, join(&details.root, &map.path).into(), longest(map.width, map.height)))
                .collect(),
            item,
        }
    }

    /// Why nothing can be done with it in any program.
    pub fn unusable(&self) -> Option<Plan> {
        let details = &self.item.details;
        let main = details.files.first();
        if details.asset.missing || main.is_none_or(|file| file.missing) || !self.main.is_file() {
            return Some(Plan::blocked("Its file is not on the disk any more."));
        }
        match main.map(|file| file.content.as_str()) {
            Some("cloud") => Some(Plan::blocked("Its file is not on this computer. Open it once to download it.")),
            _ if details.asset.faulty => Some(Plan::blocked("Its file is damaged.")),
            _ => None,
        }
    }

    /// Whether a single picture holds numbers and no colors, going by its name.
    pub fn is_data(&self) -> bool {
        let guess = guess(self.name).filter(|guess| !guess.vague);
        guess.is_some_and(|guess| !matches!(guess.map, Map::BaseColor | Map::Emission | Map::Specular))
    }
}

/// One simple map, and where it is.
#[derive(Debug, Clone, Copy)]
pub struct Part<'a> {
    pub file: &'a Path,
    pub channel: Channel,
    /// What the whole file is.
    pub whole: Map,
    pub invert: bool,
    pub longest: Option<u32>,
}

impl Part<'_> {
    pub fn fill(&self) -> Fill {
        Fill::From { file: self.file.into(), channel: self.channel, invert: self.invert }
    }

    pub fn gray(&self, largest: Option<u32>) -> Recipe {
        let mut recipe = Recipe::gray(self.file, largest);
        recipe.channels = [self.fill(), self.fill(), self.fill()];
        recipe
    }
}

/// The maps of a material one by one.
#[derive(Default)]
pub struct Surfaces<'a> {
    pub color: Option<Part<'a>>,
    pub normal: Option<Part<'a>>,
    pub occlusion: Option<Part<'a>>,
    pub roughness: Option<Part<'a>>,
    pub metallic: Option<Part<'a>>,
    pub height: Option<Part<'a>>,
    pub emission: Option<Part<'a>>,
    pub opacity: Option<Part<'a>>,
    pub specular: bool,
}

impl<'a> Surfaces<'a> {
    pub fn of(asset: &'a Asset, plan: &mut Plan) -> Self {
        let mut maps = Self::default();
        let missing: Vec<&str> =
            asset.item.details.textures.iter().filter(|map| map.missing).map(|map| map.path.as_str()).collect();
        if !missing.is_empty() {
            plan.loss(format!("Textures are missing, and left out: {}", missing.join(", ")));
        }
        for (whole, file, longest) in &asset.textures {
            if Format::of(&file.to_string_lossy()).is_some_and(|format| !format.is_drawn()) {
                plan.loss(format!("{} cannot be read, and is left out.", file.display()));
                continue;
            }
            for &(channel, map) in whole.parts() {
                let part = |invert| Part { file, channel, whole: *whole, invert, longest: *longest };
                let (slot, part) = match map {
                    Map::BaseColor => (&mut maps.color, part(false)),
                    Map::Normal | Map::NormalGl | Map::NormalDx => (&mut maps.normal, part(false)),
                    Map::Roughness => (&mut maps.roughness, part(false)),
                    Map::Glossiness => (&mut maps.roughness, part(true)),
                    Map::Metallic => (&mut maps.metallic, part(false)),
                    Map::Occlusion => (&mut maps.occlusion, part(false)),
                    Map::Height => (&mut maps.height, part(false)),
                    Map::Emission => (&mut maps.emission, part(false)),
                    Map::Opacity => (&mut maps.opacity, part(false)),
                    _ => {
                        maps.specular |= map == Map::Specular;
                        continue;
                    }
                };
                // Maps with a file of their own come first in the list.
                slot.get_or_insert(part);
            }
        }
        maps
    }

    /// The one file that has occlusion, roughness and metal exactly as `map` has them.
    pub fn ready_as(&self, map: Map) -> Option<Part<'a>> {
        let parts = [self.occlusion, self.roughness, self.metallic];
        let first = parts.iter().flatten().next()?;
        parts.iter().flatten().all(|part| part.whole == map && part.file == first.file).then_some(*first)
    }

    /// Occlusion, roughness and metal in red, green and blue. Missing ones are white.
    pub fn packed(&self, largest: Option<u32>) -> Option<Recipe> {
        let parts = [self.occlusion, self.roughness, self.metallic];
        parts.iter().any(Option::is_some).then(|| Recipe {
            channels: parts.map(|part| part.map_or(Fill::Value(255), |part| part.fill())),
            alpha: None,
            is_color: false,
            largest,
        })
    }

    /// Which way green points in the normal map. Says how it was found out if the name
    /// of the file does not tell.
    pub fn green(&self, options: &Options, plan: &mut Plan) -> Green {
        let Some(normal) = &self.normal else { return Green::Up };
        match (normal.whole, options.normals) {
            (Map::NormalGl, _) => Green::Up,
            (Map::NormalDx, _) => Green::Down,
            (_, Normals::Up) => Green::Up,
            (_, Normals::Down) => Green::Down,
            (_, Normals::Detect) => match found_green(normal.file) {
                Some(Green::Up) => Green::Up,
                Some(Green::Down) => {
                    plan.info("Going by its pixels, the normal map is made for DirectX.");
                    Green::Down
                }
                None => {
                    plan.info("The normal map does not say whether it is for OpenGL or DirectX. It is taken as OpenGL.");
                    Green::Up
                }
            },
        }
    }
}

/// What was found out about normal maps, by path and time of change. Opening large
/// pictures takes a while, and each change of an option asks again.
static FOUND: Mutex<BTreeMap<(PathBuf, i64), Option<Green>>> = Mutex::new(BTreeMap::new());

fn found_green(file: &Path) -> Option<Green> {
    let changed = std::fs::metadata(file).and_then(|data| data.modified()).map_or(0, milliseconds);
    let key = (file.to_path_buf(), changed);
    let known = || FOUND.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(found) = known().get(&key) {
        return *found;
    }
    let found = open(file).ok().and_then(|picture| green(&picture));
    known().insert(key, found);
    found
}

/// Looks at many normal maps at once, so that the plans that follow have their answers.
pub fn look_ahead(items: &[&Item], options: &Options) {
    if options.normals != Normals::Detect {
        return;
    }
    items.par_iter().for_each(|item| {
        let details = &item.details;
        for map in details.textures.iter().filter(|map| map.map == Map::Normal && !map.missing) {
            found_green(Path::new(&join(&details.root, &map.path)));
        }
    });
}
