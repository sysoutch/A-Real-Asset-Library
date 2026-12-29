//! What all programs want to know about the files of an asset, and about the maps of a
//! material, whichever way they are packed.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use asset_library_core::assets::join;
use asset_library_core::formats::Format;
use asset_library_core::maps::{guess, Channel, Map};
use asset_library_core::milliseconds;
use asset_library_core::pictures::open;
use asset_library_core::unity::Dress;
use rayon::prelude::*;

use crate::pictures::{green, Fill, Green, Recipe};
use crate::plan::{Make, Plan};
use crate::{Item, Normals, Options, Transparency};

/// A texture, what it is for, and its longer side.
pub type Texture = (Map, PathBuf, Option<u32>);

/// A material: its maps, and the numbers that go with them.
#[derive(Debug, Clone, Default)]
pub struct Look {
    /// What it is called in the model.
    pub name: String,
    pub textures: Vec<Texture>,
    pub color: Option<[f64; 4]>,
    pub metallic: Option<f64>,
    pub roughness: Option<f64>,
    /// Pixels that are less solid than this are holes.
    pub cutoff: Option<f64>,
    pub transparent: bool,
    /// How often the textures repeat.
    pub scale: Option<[f64; 2]>,
    /// The light that it gives off, times the emission map.
    pub emission: Option<[f64; 3]>,
    /// Whether the points of the model have colors, which count times the others.
    pub painted: bool,
}

impl Look {
    /// The material of a Unity pack, for a model in it.
    pub fn of_dress(dress: &Dress, root: &str) -> Self {
        Self {
            name: dress.name.clone(),
            textures: dress.textures.iter().map(|one| (one.map, join(root, &one.path).into(), None)).collect(),
            color: dress.color,
            metallic: dress.metallic,
            roughness: dress.smoothness.map(|smooth| 1.0 - smooth),
            cutoff: dress.cutoff,
            transparent: dress.transparent,
            scale: dress.textures.first().map(|one| one.scale).filter(|scale| *scale != [1.0, 1.0]),
            emission: None,
            painted: false,
        }
    }

    /// The material that an asset is, with what the user wants of its opacity map.
    pub fn of_material(asset: &Asset, options: &Options) -> Self {
        let has_opacity = asset.textures.iter().any(|(map, ..)| map.parts().iter().any(|(_, part)| *part == Map::Opacity));
        Self {
            name: asset.name.into(),
            textures: asset.textures.clone(),
            cutoff: (has_opacity && options.transparency == Transparency::Holes).then_some(0.5),
            transparent: has_opacity && options.transparency == Transparency::Glass,
            ..Self::default()
        }
    }
}

/// How to get a map as a file of its own.
#[derive(Debug, Clone)]
pub struct Ready {
    pub make: Make,
    /// Of the file, with its dot.
    pub ending: &'static str,
}

impl Ready {
    /// The file itself if other programs can read it and it is not too large.
    fn of(file: &Path, longest: Option<u32>, options: &Options, recipe: impl FnOnce() -> Recipe) -> Self {
        match as_is(file, longest, options) {
            Some(ending) => Self { make: Make::Copy(file.into()), ending },
            None => Self::png(recipe()),
        }
    }

    pub fn png(recipe: Recipe) -> Self {
        Self { make: Make::Picture(recipe), ending: ".png" }
    }
}

/// The ending that a picture keeps if every program can read it as it is.
pub fn as_is(file: &Path, size: Option<u32>, options: &Options) -> Option<&'static str> {
    let fits = match (size, options.largest) {
        (Some(size), Some(largest)) => size <= largest,
        (None, Some(_)) => false,
        (_, None) => true,
    };
    match Format::of(&file.to_string_lossy())?.id {
        "png" if fits => Some(".png"),
        "jpg" if fits => Some(".jpg"),
        _ => None,
    }
}

/// The files of an asset with full paths.
pub struct Asset<'a> {
    pub name: &'a str,
    pub main: PathBuf,
    pub format: Option<&'static Format>,
    /// The longer side of the main file, if it is a picture.
    pub longest: Option<u32>,
    pub textures: Vec<Texture>,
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

    /// Textures of a material that are gone.
    pub fn say_missing(&self, plan: &mut Plan) {
        let missing: Vec<&str> =
            self.item.details.textures.iter().filter(|map| map.missing).map(|map| map.path.as_str()).collect();
        if !missing.is_empty() {
            plan.loss(format!("Textures are missing, and left out: {}", missing.join(", ")));
        }
    }

    /// A single picture for a program that reads some formats, and its ending.
    pub fn ready_picture(&self, reads: &[&str], options: &Options, plan: &mut Plan) -> (Make, String) {
        let fits = options.largest.is_none_or(|largest| self.longest.is_some_and(|longest| longest <= largest));
        let known = self.format.filter(|format| reads.contains(&format.id));
        if let Some(format) = known.filter(|_| fits) {
            return (Make::Copy(self.main.clone()), format!(".{}", format.endings[0]));
        }
        if let (None, Some(format)) = (known, self.format) {
            plan.info(format!("{} becomes PNG.", format.label));
        }
        let mut recipe = Recipe::same(&self.main, !self.is_data(), options.largest);
        recipe.alpha = Some(Fill::from(&self.main, Channel::Alpha));
        (Make::Picture(recipe), ".png".into())
    }

    /// Skies of six sides look wrong around a ball.
    pub fn say_stretched(&self, plan: &mut Plan) {
        if let (Some(width), Some(height)) = (self.item.details.asset.width, self.item.details.asset.height) {
            if width != height * 2 {
                plan.loss("It is not twice as wide as high, so the sky will look stretched.");
            }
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
    pub fn of(textures: &'a [Texture], plan: &mut Plan) -> Self {
        let mut maps = Self::default();
        for (whole, file, longest) in textures {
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

    /// The color, with the opacity map in its alpha.
    pub fn ready_color(&self, options: &Options) -> Option<Ready> {
        let same = |color: &Part| Recipe::same(color.file, true, options.largest);
        match (&self.color, &self.opacity) {
            (Some(color), None) => Some(Ready::of(color.file, color.longest, options, || same(color))),
            (color, Some(opacity)) => {
                let white = || Recipe {
                    channels: [Fill::Value(255), Fill::Value(255), Fill::Value(255)],
                    alpha: None,
                    is_color: true,
                    largest: options.largest,
                };
                let mut recipe = color.as_ref().map_or_else(white, same);
                recipe.alpha = Some(opacity.fill());
                Some(Ready::png(recipe))
            }
            (None, None) => None,
        }
    }

    /// The normal map with green the way that a program wants it.
    pub fn ready_normal(&self, wanted: Green, options: &Options, plan: &mut Plan) -> Option<Ready> {
        let normal = self.normal.as_ref()?;
        if self.green(options, plan) != wanted {
            return Some(Ready::png(Recipe::flipped(normal.file, options.largest)));
        }
        Some(Ready::of(normal.file, normal.longest, options, || Recipe::same(normal.file, false, options.largest)))
    }

    /// Occlusion, roughness and metal in red, green and blue.
    pub fn ready_packed(&self, options: &Options) -> Option<Ready> {
        let recipe = self.packed(options.largest)?;
        let ready = self.ready_as(Map::Orm);
        let copy = ready.and_then(|map| Some((map, as_is(map.file, map.longest, options)?)));
        Some(match copy {
            Some((map, ending)) => Ready { make: Make::Copy(map.file.into()), ending },
            None => Ready::png(recipe),
        })
    }

    pub fn ready_height(&self, options: &Options) -> Option<Ready> {
        let height = self.height.as_ref()?;
        Some(match height.channel {
            Channel::All => Ready::of(height.file, height.longest, options, || height.gray(options.largest)),
            _ => Ready::png(height.gray(options.largest)),
        })
    }

    pub fn ready_emission(&self, options: &Options) -> Option<Ready> {
        let emission = self.emission.as_ref()?;
        Some(Ready::of(emission.file, emission.longest, options, || Recipe::same(emission.file, true, options.largest)))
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
        for (_, file, _) in item.looks.iter().flat_map(|look| &look.textures).filter(|(map, ..)| *map == Map::Normal) {
            found_green(file);
        }
    });
}
