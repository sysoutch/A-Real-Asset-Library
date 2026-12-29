//! Carrying out a plan. Everything is written under other names first, and only when
//! all of it is there, it takes its places. Whatever fails, the project is as before.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use asset_library_core::{Error, Result};
use rayon::prelude::*;

use crate::pictures::sky;
use crate::plan::{Make, Plan, Step};

/// What files are called until they are complete.
const PART: &str = "asset-library-part";
/// What a file is called while the one that replaces it is not in its place yet.
const OLD: &str = "asset-library-old";
/// Large pictures take a lot of memory, so there are never many at once.
pub const AT_ONCE: usize = 3;

pub fn write(make: &Make, to: &Path) -> Result<()> {
    let bytes = match make {
        Make::Copy(from) => {
            fs::copy(from, to).map_err(|error| Error::file("copy", from, error))?;
            return allow_changes(to);
        }
        Make::Converted(conversion) => return conversion.take(to),
        // `Growth::steps` takes its place before.
        Make::Grown(_) => return Err(Error::Invalid("Unreal did not get to this asset.".into())),
        Make::Text(text) => text.clone().into_bytes(),
        Make::Picture(recipe) => recipe.make()?,
        Make::Developed { from, largest } => sky(from, *largest)?,
        Make::Glb(pack) => pack.make()?,
    };
    fs::write(to, bytes).map_err(|error| Error::file("write", to, error))
}

/// A copy of a write-protected file should not be a trap for the next program.
fn allow_changes(path: &Path) -> Result<()> {
    if let Ok(data) = fs::metadata(path) {
        let mut rights = data.permissions();
        if rights.readonly() {
            #[allow(clippy::permissions_set_readonly_false)]
            rights.set_readonly(false);
            fs::set_permissions(path, rights).ok();
        }
    }
    Ok(())
}

/// Adds an ending, and keeps the one that is there.
fn with(path: &Path, ending: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".");
    name.push(ending);
    name.into()
}

/// What to take back if something fails.
#[derive(Default)]
struct Undo {
    folders: Vec<PathBuf>,
    parts: Vec<PathBuf>,
    placed: Vec<PathBuf>,
    /// Where files were, which are now under another name.
    aside: Vec<PathBuf>,
}

impl Undo {
    fn run(&self) {
        self.parts.iter().chain(&self.placed).for_each(|file| {
            fs::remove_file(file).ok();
        });
        for file in &self.aside {
            fs::rename(with(file, OLD), file).ok();
        }
        // Only empty folders go.
        self.folders.iter().rev().for_each(|folder| {
            fs::remove_dir(folder).ok();
        });
    }

    fn folder(&mut self, folder: &Path) -> Result<()> {
        if folder.is_dir() {
            return Ok(());
        }
        if let Some(above) = folder.parent() {
            self.folder(above)?;
        }
        fs::create_dir(folder).map_err(|error| Error::file("create the folder", folder, error))?;
        self.folders.push(folder.into());
        Ok(())
    }

    fn place(&mut self, step: &Step, target: &Path) -> Result<()> {
        if target.exists() {
            if !step.target.replaces {
                let why = "in the meantime, somebody else made a file with this name";
                return Err(Error::file("write", target, why));
            }
            fs::rename(target, with(target, OLD)).map_err(|error| Error::file("replace", target, error))?;
            self.aside.push(target.into());
        }
        fs::rename(with(target, PART), target).map_err(|error| Error::file("write", target, error))?;
        self.placed.push(target.into());
        Ok(())
    }
}

/// Writes the files of a plan into the project. Says whether it got to the end, which it
/// does unless `stop` was set.
pub fn run(plan: &Plan, project: &Path, stop: &AtomicBool) -> Result<bool> {
    let mut undo = Undo::default();
    let done = carry_out(plan, project, stop, &mut undo);
    match done {
        Ok(true) => {
            for file in &undo.aside {
                fs::remove_file(with(file, OLD)).ok();
            }
        }
        _ => undo.run(),
    }
    done
}

fn carry_out(plan: &Plan, project: &Path, stop: &AtomicBool, undo: &mut Undo) -> Result<bool> {
    if !project.is_dir() {
        return Err(Error::NotFound(format!("The project {} is not there.", project.display())));
    }
    let place = |step: &Step| project.join(&step.target.path);
    for step in &plan.steps {
        let target = place(step);
        undo.folder(target.parent().unwrap_or(project))?;
        undo.parts.push(with(&target, PART));
    }
    for steps in plan.steps.chunks(AT_ONCE) {
        if stop.load(Ordering::Relaxed) {
            return Ok(false);
        }
        steps.par_iter().try_for_each(|step| write(&step.make, &with(&place(step), PART)))?;
    }
    if stop.load(Ordering::Relaxed) {
        return Ok(false);
    }
    for step in &plan.steps {
        undo.place(step, &place(step))?;
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::Target;

    fn plan(steps: &[(&str, Make, bool)]) -> Plan {
        let mut plan = Plan::default();
        for (path, make, replaces) in steps {
            plan.step(&Target { slot: "x".into(), path: path.to_string(), replaces: *replaces }, make.clone());
        }
        plan
    }

    fn text(text: &str) -> Make {
        Make::Text(text.into())
    }

    fn names(folder: &Path) -> Vec<String> {
        let mut names: Vec<_> =
            fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().file_name().into_string().unwrap()).collect();
        names.sort();
        names
    }

    #[test]
    fn files_are_written_and_replaced() {
        let project = tempfile::tempdir().unwrap();
        fs::write(project.path().join("old.txt"), "old").unwrap();
        let steps = plan(&[("a/b/new.txt", text("new"), false), ("old.txt", text("newer"), true)]);
        assert!(run(&steps, project.path(), &AtomicBool::new(false)).unwrap());
        assert_eq!(names(project.path()), ["a", "old.txt"]);
        assert_eq!(names(&project.path().join("a/b")), ["new.txt"]);
        assert_eq!(fs::read_to_string(project.path().join("old.txt")).unwrap(), "newer");
    }

    #[test]
    fn a_failure_leaves_the_project_as_it_was() {
        let project = tempfile::tempdir().unwrap();
        fs::write(project.path().join("old.txt"), "old").unwrap();
        fs::write(project.path().join("mine.txt"), "mine").unwrap();
        for broken in [("gone.txt", Make::Copy("nowhere".into()), false), ("mine.txt", text("not asked"), false)] {
            let steps = plan(&[("a/new.txt", text("new"), false), ("old.txt", text("newer"), true), broken]);
            assert!(run(&steps, project.path(), &AtomicBool::new(false)).is_err());
            assert_eq!(names(project.path()), ["mine.txt", "old.txt"]);
            assert_eq!(fs::read_to_string(project.path().join("old.txt")).unwrap(), "old");
            assert_eq!(fs::read_to_string(project.path().join("mine.txt")).unwrap(), "mine");
        }
        let steps = plan(&[("a/new.txt", text("new"), false)]);
        assert!(!run(&steps, project.path(), &AtomicBool::new(true)).unwrap());
        assert_eq!(names(project.path()), ["mine.txt", "old.txt"]);
    }
}
