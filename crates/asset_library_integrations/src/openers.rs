//! Programs that only open assets: Cinema 4D, 3ds Max and SketchUp. Their scenes have a
//! closed format, so the app writes nothing into their projects.
//!
//! None of them could be tried while this was written. It only uses what their makers
//! document, see `docs/integrations.md`.

use std::path::{Path, PathBuf};
use std::process::Command;

use asset_library_core::formats::Format;
use asset_library_core::{Error, Result};

use crate::installed::{listed, newest_first, known_folder, Installation};
use crate::{About, Program};

/// How a program gets a file that is not in its own format.
enum Way {
    /// As the only argument, as when somebody double-clicks it.
    Argument,
    /// With a script that it runs when it starts.
    Script { ending: &'static str, arguments: &'static [&'static str], text: fn(&str) -> String },
}

pub struct Opener {
    about: About,
    /// The format of its own scenes.
    own: &'static str,
    /// Others that it reads by itself.
    reads: &'static [&'static str],
    /// What Blender turns all other models into.
    bridge: &'static str,
    /// Its name in the list of installed programs starts like one of these.
    listed: &'static [&'static str],
    /// Where the program is, below a folder of an installation.
    exe: &'static [&'static str],
    way: Way,
}

const fn about(id: &'static str, name: &'static str) -> About {
    About { id, name, tested: "", project: None, after: None }
}

pub static CINEMA_4D: Opener = Opener {
    about: about("cinema4d", "Cinema 4D"),
    own: "c4d",
    reads: &["fbx", "obj", "stl", "abc", "dae", "usd"],
    bridge: ".fbx",
    listed: &["maxon cinema 4d", "cinema 4d"],
    exe: &["Cinema 4D.exe"],
    way: Way::Argument,
};

pub static MAX: Opener = Opener {
    about: about("max", "3ds Max"),
    own: "max",
    reads: &["fbx", "obj", "stl", "abc", "dae"],
    bridge: ".fbx",
    listed: &["autodesk 3ds max", "3ds max"],
    exe: &["3dsmax.exe"],
    way: Way::Script { ending: "ms", arguments: &["-U", "MAXScript"], text: max_script },
};

pub static SKETCHUP: Opener = Opener {
    about: about("sketchup", "SketchUp"),
    own: "skp",
    reads: &["glb", "dae", "stl", "usdz"],
    bridge: ".glb",
    listed: &["sketchup"],
    // Since 2025 it is one folder deeper.
    exe: &["SketchUp/SketchUp.exe", "SketchUp.exe"],
    way: Way::Script { ending: "rb", arguments: &["-RubyStartup"], text: sketchup_script },
};

/// `@` keeps backslashes as they are. Paths cannot have quotes in them on Windows.
fn max_script(path: &str) -> String {
    format!("importFile @\"{path}\" #noPrompt\nmax tool zoomextents all\n")
}

fn sketchup_script(path: &str) -> String {
    let path = path.replace('\\', "/").replace('\'', "\\'");
    // Right at the start there is no model yet to import into.
    format!(
        "UI.start_timer(1, false) do\n  model = Sketchup.active_model\n  \
         model.import('{path}', false)\n  model.active_view.zoom_extents\nend\n"
    )
}

impl Program for Opener {
    fn about(&self) -> &'static About {
        // There is one of each, and they are never taken down.
        match self.own {
            "c4d" => &CINEMA_4D.about,
            "max" => &MAX.about,
            _ => &SKETCHUP.about,
        }
    }

    fn installations(&self) -> Vec<Installation> {
        let is_ours = |name: &str| {
            let name = name.to_lowercase();
            self.listed.iter().any(|start| name.starts_with(start))
        };
        // Their installers do not always say where they put it.
        let usual = known_folder("ProgramFiles").into_iter().flat_map(|folder| {
            [folder.clone(), folder.join("Autodesk"), folder.join("SketchUp")]
        });
        let usual = usual.filter_map(|folder| std::fs::read_dir(folder).ok()).flatten().flatten();
        let usual = usual.filter(|entry| is_ours(&entry.file_name().to_string_lossy())).map(|entry| entry.path());
        let folders: Vec<PathBuf> = listed(|_, name| is_ours(name)).into_iter().chain(usual).collect();
        let programs = folders.iter().flat_map(|folder| self.exe.iter().map(|exe| folder.join(exe)));
        newest_first(programs, self.about.tested)
    }

    fn shows(&self, format: &Format) -> bool {
        format.id == self.own || self.reads.contains(&format.id)
    }

    fn bridge(&self) -> Option<&'static str> {
        Some(self.bridge)
    }

    fn show(&self, program: &Path, file: &Path, workshop: &Path) -> Result<Command> {
        let mut command = Command::new(program);
        let is_own = Format::of(&file.to_string_lossy()).is_some_and(|format| format.id == self.own);
        match &self.way {
            Way::Script { ending, arguments, text } if !is_own => {
                let script = workshop.join(format!("open.{ending}"));
                let written = std::fs::write(&script, text(&file.to_string_lossy()));
                written.map_err(|error| Error::file("write", &script, error))?;
                command.args(*arguments).arg(script);
            }
            _ => {
                command.arg(file);
            }
        }
        Ok(command)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arguments(program: &Opener, file: &str, workshop: &Path) -> Vec<String> {
        let command = program.show(Path::new("x.exe"), Path::new(file), workshop).unwrap();
        command.get_args().map(|part| part.to_string_lossy().into_owned()).collect()
    }

    #[test]
    fn own_files_are_opened_and_others_imported() {
        let workshop = tempfile::tempdir().unwrap();
        assert_eq!(arguments(&MAX, r"C:\a\b.max", workshop.path()), [r"C:\a\b.max"]);
        assert_eq!(arguments(&CINEMA_4D, r"C:\a\b.fbx", workshop.path()), [r"C:\a\b.fbx"]);
        assert_eq!(arguments(&MAX, r"C:\a\b.fbx", workshop.path())[..2], ["-U", "MAXScript"]);
        let script = std::fs::read_to_string(workshop.path().join("open.ms")).unwrap();
        assert!(script.starts_with(r#"importFile @"C:\a\b.fbx" #noPrompt"#));
        arguments(&SKETCHUP, r"C:\it's\b.glb", workshop.path());
        let script = std::fs::read_to_string(workshop.path().join("open.rb")).unwrap();
        assert!(script.contains(r"model.import('C:/it\'s/b.glb', false)"));
    }

    #[test]
    fn each_knows_its_own_name() {
        for program in [&CINEMA_4D, &MAX, &SKETCHUP] {
            assert_eq!(program.about().id, program.about.id);
        }
    }
}
