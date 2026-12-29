//! What an import is made of: steps that write one file each, and what to say about them.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use asset_library_core::export::folder_name;
use asset_library_core::{Error, Result};
use serde::Serialize;

use crate::convert::Conversion;
use crate::gltf::Pack;
use crate::pictures::Recipe;
use crate::textures::Ready;
use crate::unreal::Growth;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    /// Something is done on the way, or left to do.
    Info,
    /// Something of the asset is lost.
    Loss,
    /// It cannot be imported.
    Blocker,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Finding {
    pub level: Level,
    pub text: String,
}

/// Where the content of a new file comes from.
#[derive(Debug, Clone)]
pub enum Make {
    Copy(PathBuf),
    Text(String),
    Picture(Recipe),
    /// A picture of light, brought down to what a screen can show.
    Developed { from: PathBuf, largest: u32 },
    /// All files of a glTF model in one.
    Glb(Pack),
    /// Made by Blender, before all others.
    Converted(Box<Conversion>),
    /// A folder that Unreal fills. Other steps take its place once the files are there.
    Grown(Box<Growth>),
}

impl Make {
    /// One word for the user about what happens to the file.
    fn how(&self) -> &'static str {
        match self {
            Self::Copy(_) => "copied",
            Self::Text(_) => "written",
            Self::Picture(_) | Self::Developed { .. } | Self::Converted(_) => "converted",
            Self::Glb(_) => "packed",
            Self::Grown(_) => "made by Unreal",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Step {
    pub make: Make,
    pub target: Target,
}

/// A place in the project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    /// What the file is for, the same each time that an asset is imported.
    pub slot: String,
    /// Below the project, with `/`.
    pub path: String,
    /// There is a file of an earlier import that makes room.
    pub replaces: bool,
}

#[derive(Debug, Default)]
pub struct Plan {
    pub findings: Vec<Finding>,
    pub steps: Vec<Step>,
}

impl Plan {
    /// Nothing can be done with this asset.
    pub fn blocked(why: impl Into<String>) -> Self {
        let mut plan = Self::default();
        plan.say(Level::Blocker, why);
        plan
    }

    pub fn say(&mut self, level: Level, text: impl Into<String>) {
        self.findings.push(Finding { level, text: text.into() });
    }

    pub fn info(&mut self, text: impl Into<String>) {
        self.say(Level::Info, text);
    }

    pub fn loss(&mut self, text: impl Into<String>) {
        self.say(Level::Loss, text);
    }

    /// Findings of a part. What is true for several parts is said once.
    pub fn say_once(&mut self, part: Plan) {
        for finding in part.findings {
            if !self.findings.contains(&finding) {
                self.findings.push(finding);
            }
        }
    }

    pub fn step(&mut self, target: &Target, make: Make) {
        self.steps.push(Step { make, target: target.clone() });
    }

    pub fn is_blocked(&self) -> bool {
        self.findings.iter().any(|finding| finding.level == Level::Blocker)
    }

    pub fn files(&self) -> Vec<PlannedFile> {
        let file = |step: &Step| PlannedFile {
            path: step.target.path.clone(),
            how: step.make.how(),
            replaces: step.target.replaces,
        };
        self.steps.iter().map(file).collect()
    }
}

#[derive(Debug, Serialize)]
pub struct PlannedFile {
    pub path: String,
    pub how: &'static str,
    pub replaces: bool,
}

/// Gives out names in a project that nobody uses yet.
pub struct Names {
    project: PathBuf,
    folder: String,
    /// In small letters, because Windows sees no difference.
    given: HashSet<String>,
    /// Files of the last import of the same asset that may be replaced, by their slots.
    earlier: HashMap<String, String>,
    /// Textures of this import that several assets can use, by what they are made of.
    shared: HashMap<String, String>,
}

impl Names {
    /// `folder` is what the user wants to have inside of the folders of a program.
    pub fn new(project: &Path, folder: &str) -> Result<Self> {
        let parts = folder.split(['/', '\\']).map(str::trim).filter(|part| !part.is_empty());
        let folder: Vec<String> = parts.map(folder_name).collect();
        // `folder_name` leaves no ".." behind, but better nothing depends on that alone.
        if folder.iter().any(|part| part.starts_with('.')) {
            return Err(Error::Invalid("The name of a folder cannot start with a dot.".into()));
        }
        let folder = folder.join("/");
        Ok(Self { project: project.into(), folder, given: HashSet::new(), earlier: HashMap::new(), shared: HashMap::new() })
    }

    pub fn project(&self) -> &Path {
        &self.project
    }

    /// From now on, names go to files of this earlier import where there are some.
    pub fn replace(&mut self, earlier: HashMap<String, String>) {
        self.earlier = earlier;
    }

    /// A copy at exactly this place, because another file counts on it. What is there
    /// already is left as it is.
    pub fn beside(&mut self, plan: &mut Plan, slot: String, path: &str, from: PathBuf) {
        let earlier = self.earlier.remove(&slot).is_some_and(|earlier| earlier.eq_ignore_ascii_case(path));
        let replaces = earlier && self.project.join(path).exists();
        if (replaces || self.is_free(path)) && self.given.insert(path.to_lowercase()) {
            plan.step(&Target { slot, path: path.into(), replaces }, Make::Copy(from));
        }
    }

    /// A folder of its own for an asset, with a slash at its end, and the files of the
    /// last import in it.
    pub fn folder(&mut self, folder: &str, name: &str) -> (Target, Vec<String>) {
        let earlier = std::mem::take(&mut self.earlier);
        let before = earlier.iter().find_map(|(slot, path)| path.strip_suffix(slot.as_str())).map(str::to_string);
        let before = before.filter(|path| self.given.insert(path.trim_end_matches('/').to_lowercase()));
        let is_new = before.is_none();
        let path = before.unwrap_or_else(|| self.take("folder", folder, name, "").path + "/");
        let earlier = if is_new { Vec::new() } else { earlier.into_values().collect() };
        let replaces = !is_new && self.project.join(&path).exists();
        (Target { slot: "folder".into(), path, replaces }, earlier)
    }

    /// The name of a texture. The materials of a pack often have the same ones, and each
    /// is only written once in an import.
    pub fn texture(&mut self, plan: &mut Plan, slot: String, folder: &str, name: &str, ready: Ready) -> String {
        let key = format!("{:?}", ready.make);
        if let Some(path) = self.shared.get(&key) {
            return path.clone();
        }
        let target = self.take(slot, folder, name, ready.ending);
        plan.step(&target, ready.make);
        self.shared.insert(key, target.path.clone());
        target.path
    }

    fn is_free(&self, path: &str) -> bool {
        !self.given.contains(&path.to_lowercase()) && !is_there(&self.project.join(path))
    }

    /// `ending` with its dot.
    pub fn take(&mut self, slot: impl Into<String>, folder: &str, name: &str, ending: &str) -> Target {
        let slot = slot.into();
        if let Some(path) = self.earlier.remove(&slot) {
            if path.to_lowercase().ends_with(&ending.to_lowercase()) && self.given.insert(path.to_lowercase()) {
                let replaces = self.project.join(&path).exists();
                return Target { slot, path, replaces };
            }
        }
        let folder = [folder, &self.folder].into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join("/");
        let folder = if folder.is_empty() { folder } else { folder + "/" };
        let name = folder_name(name);
        let numbers = std::iter::once(String::new()).chain((2..).map(|number| format!(" {number}")));
        let mut paths = numbers.map(|number| format!("{folder}{name}{number}{ending}"));
        let path = paths.find(|path| self.is_free(path)).unwrap_or_default();
        self.given.insert(path.to_lowercase());
        Target { slot, path, replaces: false }
    }
}

/// Also with other capital letters: a project may move to a system where they are the same.
fn is_there(path: &Path) -> bool {
    if cfg!(windows) || path.exists() {
        return path.exists();
    }
    let (Some(folder), Some(name)) = (path.parent(), path.file_name()) else { return false };
    let name = name.to_string_lossy().to_lowercase();
    let files = std::fs::read_dir(folder).into_iter().flatten().flatten();
    files.into_iter().any(|entry| entry.file_name().to_string_lossy().to_lowercase() == name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_never_given_twice() {
        let project = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(project.path().join("images/Town")).unwrap();
        std::fs::write(project.path().join("images/Town/Brick.png"), "").unwrap();
        let mut names = Names::new(project.path(), " Town\\ ").unwrap();
        assert_eq!(names.take("a", "images", "brick", ".png").path, "images/Town/brick 2.png");
        assert_eq!(names.take("b", "images", "Brick", ".png").path, "images/Town/Brick 3.png");
        assert_eq!(names.take("c", "images", "Brick", ".jpg").path, "images/Town/Brick.jpg");
    }

    #[test]
    fn an_update_writes_to_the_same_place() {
        let project = tempfile::tempdir().unwrap();
        std::fs::write(project.path().join("brick 2.png"), "").unwrap();
        let mut names = Names::new(project.path(), "").unwrap();
        names.replace([("color".into(), "brick 2.png".into()), ("normal".into(), "gone.png".into())].into());
        let target = names.take("color", "", "brick", ".png");
        assert_eq!(target, Target { slot: "color".into(), path: "brick 2.png".into(), replaces: true });
        assert!(!names.take("normal", "", "x", ".png").replaces);
        assert!(!names.take("color", "", "brick 2", ".png").replaces, "only once");
    }

    #[test]
    fn a_folder_cannot_lead_out_of_the_project() {
        let names = |folder| Names::new(Path::new("x"), folder).map(|names| names.folder);
        assert_eq!(names("a/../b").ok(), names("a/Assets/b").ok());
        assert_eq!(names("C:/x").unwrap(), "C-/x");
        assert!(names(".editor").is_err());
    }
}
