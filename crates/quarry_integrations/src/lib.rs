//! Brings assets into the projects of other programs, such as game engines.
//!
//! Each program is one module that implements [`Program`]. It only decides what has to
//! happen. [`run`] does it, the same way for all of them, so that nothing is ever
//! replaced without being asked for, and a failed import leaves nothing behind.

mod a_real_engine;
pub mod gltf;
pub mod import;
mod installed;
pub mod pictures;
pub mod plan;
pub mod run;
pub mod store;
mod textures;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use quarry_core::assets::Details;
use quarry_core::{Error, Result};
use serde::{Deserialize, Serialize};

pub use installed::Installation;
use plan::{Names, Plan};

/// What does not change about a program.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct About {
    /// Its name in the database.
    pub id: &'static str,
    pub name: &'static str,
    /// The newest version that this was tried with, by its first two numbers.
    pub tested: &'static str,
    /// What a project of it is, for whoever has to pick one.
    pub project: &'static str,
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
    fn project(&self, path: &Path) -> Result<Found>;

    /// What has to be done for an import, and what the user should know about it.
    /// Only reads.
    fn plan(&self, item: &Item, options: &Options, names: &mut Names) -> Result<Plan>;

    fn open(&self, program: &Path, project: &Path) -> Command;
}

pub fn all() -> &'static [&'static dyn Program] {
    &[&a_real_engine::ARealEngine]
}

pub fn by_id(id: &str) -> Result<&'static dyn Program> {
    let found = all().iter().find(|program| program.about().id == id);
    found.copied().ok_or_else(|| Error::NotFound(format!("Quarry does not know a program called {id}.")))
}
