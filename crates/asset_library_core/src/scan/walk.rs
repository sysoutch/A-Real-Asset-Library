//! Finding the files of a folder that the app knows.

use std::collections::HashSet;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use walkdir::{DirEntry, WalkDir};

use super::Problem;
use crate::formats::{Family, Format};
use crate::milliseconds;

/// Folders of tools and of the system, which have no assets of the user in them.
const SKIPPED: [&str; 5] = [
    "node_modules",
    "__pycache__",
    "__macosx",
    "$recycle.bin",
    "system volume information",
];

pub(crate) fn is_skipped_folder(name: &str) -> bool {
    name.starts_with('.') || SKIPPED.contains(&name.to_lowercase().as_str())
}

pub struct Found {
    /// Relative to the root, with `/`.
    pub path: String,
    pub size: i64,
    pub modified: i64,
    pub format: &'static Format,
    pub in_cloud: bool,
}

#[derive(Default)]
pub struct Walk {
    pub files: Vec<Found>,
    pub problems: Vec<Problem>,
    /// Folders that could not be read. What is in them is not known.
    pub unread: Vec<String>,
}

/// `None` if it was stopped.
pub fn walk(root: &Path, stop: &AtomicBool, mut on_count: impl FnMut(usize)) -> Option<Walk> {
    let mut walk = Walk::default();
    let wanted = |entry: &DirEntry| {
        let skipped = entry.depth() > 0
            && entry.file_type().is_dir()
            && is_skipped_folder(&entry.file_name().to_string_lossy());
        !skipped
    };
    for entry in WalkDir::new(root).into_iter().filter_entry(wanted) {
        if stop.load(Ordering::Relaxed) {
            return None;
        }
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) => {
                let path = error.path().map_or(String::new(), |path| relative(root, path));
                let reason = error.io_error().map(ToString::to_string);
                walk.problems.push(Problem {
                    path: path.clone(),
                    message: reason.unwrap_or_else(|| error.to_string()),
                });
                walk.unread.push(path);
                continue;
            }
        };
        if !entry.file_type().is_file() {
            continue;
        }
        // Files that macOS leaves next to real ones.
        let name = entry.file_name().to_string_lossy();
        if name.starts_with("._") {
            continue;
        }
        let Some(format) = Format::of(&name) else {
            continue;
        };
        let path = relative(root, entry.path());
        match entry.metadata() {
            Ok(data) => walk.files.push(Found {
                path,
                size: data.len() as i64,
                modified: data.modified().map_or(0, milliseconds),
                format,
                in_cloud: is_in_cloud(&data),
            }),
            Err(error) => {
                walk.problems.push(Problem { path: path.clone(), message: error.to_string() });
                walk.unread.push(path);
            }
        }
        on_count(walk.files.len());
    }
    leave_out_strange_buffers(&mut walk.files);
    Some(walk)
}

/// Many programs have `.bin` files. Only those near a glTF can belong to one.
fn leave_out_strange_buffers(files: &mut Vec<Found>) {
    let folder = |path: &str| path.rsplit_once('/').map_or(String::new(), |(folder, _)| folder.into());
    let models: HashSet<String> = files
        .iter()
        .filter(|file| file.format.id == "gltf")
        .map(|file| folder(&file.path))
        .collect();
    files.retain(|file| {
        file.format.family != Family::Support || file.format.id != "bin" || {
            let own = folder(&file.path);
            let above = folder(&own);
            models.contains(&own) || (!own.is_empty() && models.contains(&above))
        }
    });
}

pub(crate) fn relative(root: &Path, path: &Path) -> String {
    let path = path.strip_prefix(root).unwrap_or(path);
    let parts = path.components().map(|part| part.as_os_str().to_string_lossy());
    parts.collect::<Vec<_>>().join("/")
}

/// OneDrive and others show files that are not on this computer yet.
#[cfg(windows)]
fn is_in_cloud(data: &std::fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const OFFLINE: u32 = 0x1000;
    const RECALL_ON_OPEN: u32 = 0x4_0000;
    const RECALL_ON_DATA_ACCESS: u32 = 0x40_0000;
    data.file_attributes() & (OFFLINE | RECALL_ON_OPEN | RECALL_ON_DATA_ACCESS) != 0
}

#[cfg(not(windows))]
fn is_in_cloud(_: &std::fs::Metadata) -> bool {
    false
}
