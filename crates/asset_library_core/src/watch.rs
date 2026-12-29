//! Noticing changes in folders while the app runs.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use notify::{EventKind, RecommendedWatcher, RecursiveMode};
use notify_debouncer_full::{new_debouncer, DebounceEventResult, Debouncer, RecommendedCache};

use crate::formats::Format;
use crate::scan::walk::is_skipped_folder;
use crate::{Error, Result};

/// Copying a large folder makes thousands of events. Wait until it is quiet.
const QUIET: Duration = Duration::from_secs(2);

type Watch = Debouncer<RecommendedWatcher, RecommendedCache>;

/// Watches folders, and tells `on_change` the id of one in which something
/// happened that matters.
pub struct Watcher {
    on_change: Arc<dyn Fn(i64) + Send + Sync>,
    watches: HashMap<i64, (PathBuf, Watch)>,
}

impl Watcher {
    pub fn new(on_change: impl Fn(i64) + Send + Sync + 'static) -> Self {
        Self { on_change: Arc::new(on_change), watches: HashMap::new() }
    }

    /// Watches exactly these folders. Returns what could not be watched.
    pub fn set(&mut self, roots: &[(i64, PathBuf)]) -> Vec<Error> {
        self.watches
            .retain(|id, (path, _)| roots.iter().any(|(other, root)| other == id && root == path));
        let mut errors = Vec::new();
        for (id, path) in roots {
            if self.watches.contains_key(id) || !path.is_dir() {
                continue;
            }
            match self.watch(*id, path) {
                Ok(watch) => {
                    self.watches.insert(*id, (path.clone(), watch));
                }
                Err(error) => errors.push(error),
            }
        }
        errors
    }

    fn watch(&self, id: i64, root: &Path) -> Result<Watch> {
        let on_change = self.on_change.clone();
        let folder = root.to_path_buf();
        let tell = move |result: DebounceEventResult| {
            let matters = match result {
                Ok(events) => events.iter().any(|event| {
                    !matches!(event.kind, EventKind::Access(_))
                        && event.paths.iter().any(|path| is_relevant(&folder, path))
                }),
                // Events were lost, so look for yourself.
                Err(_) => true,
            };
            if matters {
                on_change(id);
            }
        };
        let problem = |error: notify::Error| Error::file("watch", root, error);
        let mut watch = new_debouncer(QUIET, None, tell).map_err(problem)?;
        watch.watch(root, RecursiveMode::Recursive).map_err(problem)?;
        Ok(watch)
    }
}

/// Whether a scan could find something new because of this path.
fn is_relevant(root: &Path, path: &Path) -> bool {
    let Ok(inside) = path.strip_prefix(root) else {
        return false;
    };
    let mut parts: Vec<_> = inside.iter().map(|part| part.to_string_lossy()).collect();
    let Some(name) = parts.pop() else {
        return false;
    };
    if parts.iter().any(|part| is_skipped_folder(part)) {
        return false;
    }
    // Something without an ending may be a folder with assets in it.
    Format::of(&name).is_some() || (!name.contains('.') && !is_skipped_folder(&name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_assets_and_folders_matter() {
        let root = Path::new("/assets");
        let matters = |path: &str| is_relevant(root, &root.join(path));
        assert!(matters("wood/oak.png"));
        assert!(matters("wood"));
        assert!(!matters("wood/oak.png.tmp"));
        assert!(!matters(".git/index"));
        assert!(!matters("node_modules/a/logo.png"));
        assert!(!is_relevant(root, root));
    }
}
