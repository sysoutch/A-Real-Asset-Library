//! Brings assets into the projects of other programs, such as game engines.
//!
//! Each program is one module that implements [`Program`]. It only decides what has to
//! happen. [`run`] does it, the same way for all of them, so that nothing is ever
//! replaced without being asked for, and a failed import leaves nothing behind.

mod a_real_engine;
mod blender;
pub mod convert;
pub mod gltf;
pub mod import;
mod installed;
mod openers;
mod outside;
pub mod pictures;
pub mod plan;
pub mod run;
pub mod store;
pub mod textures;
mod unity;
mod unreal;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use asset_library_core::assets::Details;
use asset_library_core::formats::Format;
use asset_library_core::{Error, Result};
use serde::{Deserialize, Serialize};

pub use blender::BLENDER;
pub use installed::Installation;
use plan::{Names, Plan};
use textures::Look;

/// What does not change about a program.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct About {
    /// Its name in the database.
    pub id: &'static str,
    pub name: &'static str,
    /// The newest version that this was tried with, by its first two numbers. Empty if
    /// nobody could try it yet.
    pub tested: &'static str,
    /// What a project of it is, for whoever has to pick one. `None` if the app imports
    /// nothing into its projects, and only opens files in it.
    pub project: Option<&'static str>,
    /// What is left to do in the program after an import.
    pub after: Option<&'static str>,
}

/// How to import. What an asset has no use for is ignored.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Options {
    /// A folder inside of those for each kind of file. May be empty.
    pub folder: String,
    /// The longest side of a picture. Larger ones are made smaller.
    pub largest: Option<u32>,
    pub normals: Normals,
    pub transparency: Transparency,
    /// How deep heights go, in meters. 0 leaves them out.
    pub depth: f32,
    /// What to do with assets that are in the project already, and up to date or changed there.
    pub existing: Existing,
    /// There is a Blender that can convert files. Nothing that the user chooses here.
    #[serde(skip)]
    pub blender: bool,
    /// The installation of the program that the user picked.
    #[serde(skip)]
    pub chosen: Option<PathBuf>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            folder: String::new(),
            largest: None,
            normals: Normals::Detect,
            transparency: Transparency::Holes,
            depth: 0.0,
            existing: Existing::Skip,
            blender: false,
            chosen: None,
        }
    }
}

/// Which way green points in normal maps whose name does not say so.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Normals {
    Detect,
    Up,
    Down,
}

/// What an opacity map does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Transparency {
    /// For leaves and fences.
    Holes,
    /// For glass.
    Glass,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Existing {
    Skip,
    Replace,
    /// Another copy, with a number.
    Copy,
}

/// An asset with all that a program may want to know about it.
#[derive(Debug)]
pub struct Item {
    pub details: Details,
    /// Files that a model names and that are elsewhere, by their names in small letters.
    pub links: HashMap<String, PathBuf>,
    /// What a pack around a model says about its materials.
    pub looks: Vec<Look>,
    pub tags: Vec<String>,
    pub note: String,
}

/// A file that a program needs once in a project, to understand what the app writes.
pub struct Helper {
    /// Below the project, with `/`.
    pub path: &'static str,
    pub text: &'static str,
}

/// A project that a program can open.
#[derive(Debug, Serialize)]
pub struct Found {
    /// The folder that files go into.
    pub path: PathBuf,
    pub name: String,
}

pub trait Program: Send + Sync {
    fn about(&self) -> &'static About;

    /// Those that can be found. None is no mistake.
    fn installations(&self) -> Vec<Installation>;

    /// Projects that the program itself remembers.
    fn recent(&self) -> Vec<PathBuf> {
        Vec::new()
    }

    /// The project at this place, if there is one.
    fn project(&self, path: &Path) -> Result<Found> {
        Err(Error::Invalid(format!("The app imports nothing into {}.", path.display())))
    }

    /// The installation that a project was made with, if that matters.
    fn installation_for(&self, _project: &Path, chosen: Option<PathBuf>) -> Result<PathBuf> {
        let about = self.about();
        let lost = || format!("{} was not found on this computer. Choose where it is in the settings.", about.name);
        chosen.ok_or_else(|| Error::NotFound(lost()))
    }

    /// Whether height maps are used, which need a depth.
    fn has_heights(&self) -> bool {
        true
    }

    /// Whether the materials inside of glTF files are wanted as textures of their own.
    fn unpacks(&self) -> bool {
        false
    }

    fn helper(&self) -> Option<Helper> {
        None
    }

    /// What has to be done for an import, and what the user should know about it.
    /// Only reads.
    fn plan(&self, _item: &Item, _options: &Options, _names: &mut Names) -> Result<Plan> {
        Ok(Plan::blocked("The app imports nothing into this program."))
    }

    fn open(&self, program: &Path, _project: &Path) -> Command {
        Command::new(program)
    }

    /// Whether [`Program::show`] can open such a file.
    fn shows(&self, _format: &Format) -> bool {
        false
    }

    /// What Blender should turn models into that the program cannot open itself.
    fn bridge(&self) -> Option<&'static str> {
        None
    }

    /// Starts the program with a file in it, in a scene that is not saved yet.
    /// `workshop` is a folder that stays while the program runs.
    fn show(&self, program: &Path, file: &Path, _workshop: &Path) -> Result<Command> {
        let mut command = Command::new(program);
        command.arg(file);
        Ok(command)
    }
}

pub fn all() -> &'static [&'static dyn Program] {
    static ALL: [&dyn Program; 7] = [
        &a_real_engine::ARealEngine,
        &blender::Blender,
        &unity::Unity,
        &unreal::Unreal,
        &openers::CINEMA_4D,
        &openers::MAX,
        &openers::SKETCHUP,
    ];
    &ALL
}

pub fn by_id(id: &str) -> Result<&'static dyn Program> {
    let found = all().iter().find(|program| program.about().id == id);
    found.copied().ok_or_else(|| Error::NotFound(format!("The app does not know a program called {id}.")))
}
