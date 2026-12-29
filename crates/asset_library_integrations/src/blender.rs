//! Blender. A project is any folder: it becomes a library for Blender's asset browser,
//! with one file for each asset. Everything is packed into the files, so they can be moved.

use std::path::{Path, PathBuf};

use asset_library_core::formats::{Family, Format, Kind};
use asset_library_core::{Error, Result};

use crate::convert::{opens, Conversion};
use crate::installed::{listed, newest_first, on_path, settings_folder, Installation};
use crate::plan::{Make, Names, Plan};
use crate::textures::Asset;
use crate::{About, Found, Item, Options, Program};

pub struct Blender;

pub const BLENDER: &str = "blender";

static ABOUT: About = About {
    id: BLENDER,
    name: "Blender",
    tested: "5.1",
    project: Some("Any folder, which then works as an asset library"),
    after: Some(
        "To see them in the asset browser, add the folder once in Blender: Edit, Preferences, File Paths, Asset Libraries.",
    ),
};

const EXE: &str = if cfg!(windows) { "blender.exe" } else { "blender" };
const SETTINGS: &str = if cfg!(windows) { "Blender Foundation/Blender" } else { "blender" };

impl Program for Blender {
    fn about(&self) -> &'static About {
        &ABOUT
    }

    fn installations(&self) -> Vec<Installation> {
        let folders = listed(|_, name| name.eq_ignore_ascii_case("blender"));
        newest_first(folders.into_iter().map(|folder| folder.join(EXE)).chain(on_path(EXE)), ABOUT.tested)
    }

    /// The folders of the files that were open lately, in any version.
    fn recent(&self) -> Vec<PathBuf> {
        let Some(home) = settings_folder().map(|folder| folder.join(SETTINGS)) else {
            return Vec::new();
        };
        let versions = std::fs::read_dir(home).into_iter().flatten().flatten().map(|entry| entry.path());
        let mut lists: Vec<_> = versions
            .map(|version| version.join("config/recent-files.txt"))
            .filter_map(|list| Some((std::fs::metadata(&list).ok()?.modified().ok()?, list)))
            .collect();
        lists.sort_unstable_by(|one, other| other.cmp(one));
        let mut folders: Vec<PathBuf> = Vec::new();
        for (_, list) in lists {
            for file in std::fs::read_to_string(list).unwrap_or_default().lines() {
                let Some(folder) = Path::new(file).parent().filter(|folder| folder.is_absolute()) else { continue };
                if !folders.iter().any(|known| known == folder) {
                    folders.push(folder.into());
                }
            }
        }
        folders
    }

    fn project(&self, path: &Path) -> Result<Found> {
        if !path.is_dir() {
            return Err(Error::NotFound(format!("{} is not a folder.", path.display())));
        }
        let name = path.file_name().map_or_else(|| "Assets".into(), |name| name.to_string_lossy().into_owned());
        Ok(Found { path: path.into(), name })
    }

    fn plan(&self, item: &Item, options: &Options, names: &mut Names) -> Result<Plan> {
        let asset = Asset::of(item);
        if let Some(plan) = asset.unusable() {
            return Ok(plan);
        }
        let Some(format) = asset.format else { return Ok(Plan::blocked("This format is not known.")) };
        let mut plan = Plan::default();
        let is_material = !item.details.textures.is_empty();
        if is_material || opens(format) || item.details.asset.kind == Kind::Hdri.key() {
            if !options.blender {
                return Ok(Plan::blocked("Blender was not found on this computer. Choose where it is in the settings."));
            }
            asset.say_missing(&mut plan);
            let (slot, make) = if is_material {
                ("material", Conversion::material(item, &asset, options, &mut plan))
            } else if opens(format) {
                ("model", Conversion::model(item, &asset, ".blend", false, options, &mut plan))
            } else {
                asset.say_stretched(&mut plan);
                ("sky", Conversion::sky(item, &asset))
            };
            plan.step(&names.take(slot, "", asset.name, ".blend"), Make::Converted(Box::new(make)));
            return Ok(plan);
        }
        match format.family {
            Family::Picture | Family::Audio => {
                // Not made assets of: the asset browser has no place for them.
                let ending = asset.main.extension().map(|ending| format!(".{}", ending.to_string_lossy()));
                let folder = if format.family == Family::Audio { "sounds" } else { "textures" };
                let target = names.take("file", folder, asset.name, &ending.unwrap_or_default());
                plan.step(&target, Make::Copy(asset.main.clone()));
                Ok(plan)
            }
            _ => Ok(Plan::blocked(format!("Blender cannot open {} files.", format.label))),
        }
    }

    fn shows(&self, format: &Format) -> bool {
        opens(format)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blender_opens_models_and_its_own_files() {
        let can = |id| opens(Format::from_id(id).unwrap());
        assert!(can("fbx") && can("blend") && can("usdz"));
        assert!(!can("max") && !can("png"));
    }
}
