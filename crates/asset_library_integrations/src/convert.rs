//! Turning models into other formats, and making files for Blender's asset browser. An
//! installed Blender does the work, with the script in `scripts/blender.py`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, OnceLock};

use asset_library_core::assets::join;
use asset_library_core::formats::{Family, Format};
use asset_library_core::{Error, Result};
use rayon::prelude::*;
use serde_json::{json, Value};

use crate::outside::work_off;
use crate::pictures::Green;
use crate::plan::{Make, Plan};
use crate::run::{write, AT_ONCE};
use crate::textures::{Asset, Look, Surfaces};
use crate::{Item, Options};

const SCRIPT: &str = include_str!("../scripts/blender.py");
/// Of a surface without a map that says it.
const USUAL_ROUGHNESS: f64 = 0.8;

/// One file that Blender makes.
#[derive(Debug, Clone)]
pub struct Conversion {
    /// What the script wants to know.
    pub job: Value,
    /// Made before the script runs. The job names them by their numbers.
    textures: Vec<Make>,
    ending: &'static str,
    /// The finished file, or what went wrong. Empty until Blender was there.
    made: Arc<OnceLock<std::result::Result<PathBuf, String>>>,
}

/// What Blender can open.
pub fn opens(format: &Format) -> bool {
    format.id == "blend" || (format.family == Family::Model && format.id != "bvh")
}

/// Makes the textures of a job in a folder. The job then knows where they are.
pub fn paint(job: &Value, textures: &[Make], folder: &Path) -> Result<Value> {
    std::fs::create_dir_all(folder).map_err(|error| Error::file("create the folder", folder, error))?;
    let place = |(number, make): (usize, &Make)| match make {
        Make::Copy(file) => file.clone(),
        _ => folder.join(format!("{number}.png")),
    };
    let paths: Vec<PathBuf> = textures.iter().enumerate().map(place).collect();
    let all: Vec<_> = textures.iter().zip(&paths).collect();
    all.chunks(AT_ONCE).try_for_each(|some| {
        let needed = some.par_iter().filter(|(make, _)| !matches!(make, Make::Copy(_)));
        needed.try_for_each(|(make, path)| write(make, path))
    })?;
    let mut job = job.clone();
    job["textures"] = json!(paths);
    Ok(job)
}

/// The materials in the words of the scripts, and the textures that they need.
pub fn looks(looks: &[Look], green: Green, options: &Options, plan: &mut Plan) -> (Vec<Value>, Vec<Make>) {
    let mut textures = Vec::new();
    let mut described = Vec::new();
    // What there is to say about one normal map is true for all.
    let mut said = Plan::default();
    for look in looks {
        let maps = Surfaces::of(&look.textures, &mut said);
        let mut own = BTreeMap::new();
        let ready = [
            ("color", maps.ready_color(options)),
            ("normal", maps.ready_normal(green, options, &mut said)),
            ("surface", maps.ready_packed(options)),
            ("emission", maps.ready_emission(options)),
            ("height", maps.ready_height(options).filter(|_| options.depth > 0.0)),
        ];
        for (name, ready) in ready {
            if let Some(ready) = ready {
                own.insert(name, textures.len());
                textures.push(ready.make);
            }
        }
        described.push(json!({
            "name": look.name,
            "maps": own,
            "color": look.color,
            "painted": look.painted,
            "glow": look.emission.or(maps.emission.map(|_| [1.0; 3])),
            "metallic": look.metallic.unwrap_or(0.0),
            "roughness": look.roughness.unwrap_or(USUAL_ROUGHNESS),
            "hasMetallic": maps.metallic.is_some(),
            "hasRoughness": maps.roughness.is_some(),
            "hasOcclusion": maps.occlusion.is_some(),
            "cutoff": look.cutoff,
            "transparent": look.transparent,
            "scale": look.scale,
            "depth": options.depth,
        }));
    }
    plan.say_once(said);
    (described, textures)
}

impl Conversion {
    fn new(job: Value, textures: Vec<Make>, ending: &'static str) -> Self {
        Self { job, textures, ending, made: Arc::default() }
    }

    /// A model in another format. `tidy` leaves out what only engines with levels of
    /// detail and collision shapes know what to do with.
    pub fn model(item: &Item, asset: &Asset, ending: &'static str, tidy: bool, options: &Options, plan: &mut Plan) -> Self {
        let (described, textures) = looks(&item.looks, Green::Up, options, plan);
        Self::new(
            json!({
                "kind": "model",
                "name": asset.name,
                "from": asset.main,
                "pictures": pictures_of(item),
                "looks": described,
                "tidy": tidy,
                "embed": true,
                "tags": item.tags,
                "note": item.note,
            }),
            textures,
            ending,
        )
    }

    /// A model in another format with the materials that it has. `embed` puts their
    /// pictures into the file.
    pub fn plain(item: &Item, asset: &Asset, ending: &'static str, embed: bool) -> Self {
        let job = json!({
            "kind": "model",
            "name": asset.name,
            "from": asset.main,
            "pictures": pictures_of(item),
            "looks": [],
            "tidy": false,
            "embed": embed,
        });
        Self::new(job, Vec::new(), ending)
    }

    /// A Blender file with a material in it.
    pub fn material(item: &Item, asset: &Asset, options: &Options, plan: &mut Plan) -> Self {
        let look = Look::of_material(asset, options);
        let (described, textures) = looks(&[look], Green::Up, options, plan);
        let job = json!({ "kind": "material", "name": asset.name, "looks": described, "tags": item.tags, "note": item.note });
        Self::new(job, textures, ".blend")
    }

    /// A Blender file with the light of an HDRI in it.
    pub fn sky(item: &Item, asset: &Asset) -> Self {
        let job = json!({ "kind": "sky", "name": asset.name, "from": asset.main, "tags": item.tags, "note": item.note });
        Self::new(job, Vec::new(), ".blend")
    }

    pub fn name(&self) -> &str {
        self.job["name"].as_str().unwrap_or_default()
    }

    /// Puts the finished file into its place.
    pub fn take(&self, to: &Path) -> Result<()> {
        match self.made.get() {
            Some(Ok(from)) => std::fs::copy(from, to).map(drop).map_err(|error| Error::file("write", to, error)),
            Some(Err(why)) => Err(Error::File(why.clone())),
            None => Err(Error::Invalid("Blender did not get to this file.".into())),
        }
    }

    /// Starts Blender with the model in a new scene, for the user to work on.
    pub fn open(&self, blender: &Path, folder: &Path) -> Result<Command> {
        let problem = |error: std::io::Error| Error::file("write", folder, error);
        let job = paint(&self.job, &self.textures, folder)?;
        let (script, list) = (folder.join("blender.py"), folder.join("jobs.json"));
        std::fs::write(&script, SCRIPT).map_err(problem)?;
        std::fs::write(&list, json!([job]).to_string()).map_err(problem)?;
        let mut command = Command::new(blender);
        command.arg("--python").arg(&script).arg("--").arg(&list).arg("--open");
        Ok(command)
    }

    fn fail(&self, why: &str) {
        self.made.set(Err(format!("Blender could not convert it: {why}"))).ok();
    }
}

/// All pictures that belong to a model, by their names in small letters.
pub fn pictures_of(item: &Item) -> BTreeMap<String, PathBuf> {
    let details = &item.details;
    let is_picture = |path: &str| Format::of(path).is_some_and(|format| format.family == Family::Picture);
    let own = details.files.iter().filter(|file| !file.missing && is_picture(&file.path)).map(|file| {
        let name = file.path.rsplit('/').next().unwrap_or(&file.path).to_lowercase();
        (name, join(&details.root, &file.path).into())
    });
    let elsewhere = item.links.iter().filter(|(name, _)| is_picture(name)).map(|(name, path)| (name.clone(), path.clone()));
    elsewhere.chain(own).collect()
}

/// Lets Blender make all of these files, in `folder`. Those that it cannot make say so
/// when they are needed. `on_start` gets the number of each before it begins.
/// `false` if it was stopped.
pub fn convert(
    blender: &Path,
    all: &[(&Conversion, Option<Vec<u8>>)],
    folder: &Path,
    stop: &AtomicBool,
    on_start: &mut dyn FnMut(usize),
) -> Result<bool> {
    let problem = |error: std::io::Error| Error::file("write", folder, error);
    let mut jobs = Vec::new();
    for (index, (conversion, picture)) in all.iter().enumerate() {
        let own = folder.join(index.to_string());
        let made = paint(&conversion.job, &conversion.textures, &own);
        let mut job = match made {
            Ok(job) => job,
            Err(error) => {
                conversion.fail(&error.to_string());
                continue;
            }
        };
        if let Some(picture) = picture {
            let path = own.join("preview.webp");
            std::fs::write(&path, picture).map_err(problem)?;
            job["picture"] = json!(path);
        }
        job["to"] = json!(own.join(format!("made{}", conversion.ending)));
        jobs.push((index, job));
    }
    let script = folder.join("blender.py");
    std::fs::write(&script, SCRIPT).map_err(problem)?;
    let list = folder.join("jobs.json");
    let command = || {
        let mut command = Command::new(blender);
        command.args(["--background", "--factory-startup", "--python-exit-code", "1", "--python"]);
        command.arg(&script).arg("--").arg(&list);
        command
    };
    work_off(blender, &command, jobs, &list, stop, on_start, &mut |index, end| {
        let conversion = all[index].0;
        match end {
            Err(why) => conversion.fail(&why),
            Ok(job) => match job["to"].as_str().map(PathBuf::from).filter(|path| path.is_file()) {
                Some(path) => drop(conversion.made.set(Ok(path))),
                None => conversion.fail("it wrote nothing"),
            },
        }
    })
}
