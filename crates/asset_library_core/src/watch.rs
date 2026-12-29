//! Noticing changes in folders while the app runs.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use notify::event::ModifyKind;
use notify::{Config, Event, EventKind, RecommendedWatcher, RecursiveMode};
use notify_debouncer_full::{new_debouncer_opt, DebounceEventResult, Debouncer, NoCache};

use crate::formats::Format;
use crate::scan::walk::is_skipped_folder;
use crate::{Error, Result};

/// Copying a large folder makes thousands of events. Wait until it is quiet.
const QUIET: Duration = Duration::from_secs(2);

/// Without a cache. The usual one opens every file below the folder at the start, only to
/// tell better what was renamed, and with a million files that takes minutes.
type Watch = Debouncer<RecommendedWatcher, NoCache>;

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
                Ok(events) => events.iter().any(|event| is_news(&folder, event)),
                // Events were lost, so look for yourself.
                Err(_) => true,
            };
            if matters {
                on_change(id);
            }
        };
        let problem = |error: notify::Error| Error::file("watch", root, error);
        let mut watch = new_debouncer_opt(QUIET, None, tell, NoCache, Config::default()).map_err(problem)?;
        watch.watch(root, RecursiveMode::Recursive).map_err(problem)?;
        Ok(watch)
    }
}

/// Whether a scan could find something new because of this event.
fn is_news(root: &Path, event: &Event) -> bool {
    // Events were lost, so look for yourself.
    if event.need_rescan() {
        return true;
    }
    !matches!(event.kind, EventKind::Access(_)) && event.paths.iter().any(|path| is_relevant(root, path, event.kind))
}

fn is_relevant(root: &Path, path: &Path, kind: EventKind) -> bool {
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
    if Format::of(&name).is_some() {
        return true;
    }
    if is_skipped_folder(&name) {
        return false;
    }
    match kind {
        // A folder may have come with assets in it.
        EventKind::Create(_) => path.is_dir(),
        // What is gone cannot be asked any more. Without an ending it was most likely a folder.
        EventKind::Remove(_) | EventKind::Modify(ModifyKind::Name(_)) => path.is_dir() || !name.contains('.'),
        // A folder changes with each file that is written in it, and that file has its own event.
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::channel;
    use std::time::Instant;

    use notify::event::{CreateKind, RemoveKind, RenameMode};

    use super::*;

    const WRITTEN: EventKind = EventKind::Modify(ModifyKind::Any);
    const MADE: EventKind = EventKind::Create(CreateKind::Any);
    const RENAMED: EventKind = EventKind::Modify(ModifyKind::Name(RenameMode::Any));
    const REMOVED: EventKind = EventKind::Remove(RemoveKind::Any);

    #[test]
    fn only_assets_and_folders_matter() {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path();
        std::fs::create_dir_all(root.join("wood/pack v1.2")).unwrap();
        std::fs::write(root.join("LICENSE"), "").unwrap();
        let matters = |kind, path: &str| is_news(root, &Event::new(kind).add_path(root.join(path)));

        assert!(matters(WRITTEN, "wood/oak.png"));
        assert!(matters(MADE, "wood"));
        assert!(matters(MADE, "wood/pack v1.2"));
        assert!(matters(RENAMED, "wood"));
        assert!(matters(REMOVED, "wood"));
        assert!(!matters(MADE, "LICENSE"));
        assert!(!matters(MADE, "wood/oak.png.tmp"));
        assert!(!matters(WRITTEN, ".git/index"));
        assert!(!matters(MADE, "node_modules/a/logo.png"));
        assert!(!matters(WRITTEN, ""));
        // Each file that is written in a folder also changes the folder.
        assert!(!matters(WRITTEN, "wood"));
    }

    #[test]
    fn looks_again_when_events_were_lost() {
        let lost = Event::new(EventKind::Other).set_flag(notify::event::Flag::Rescan);
        assert!(is_news(Path::new("/assets"), &lost));
    }

    #[test]
    fn hears_of_a_new_asset_and_not_of_other_files() {
        let folder = tempfile::tempdir().unwrap();
        std::fs::create_dir(folder.path().join("wood")).unwrap();
        let (sender, heard) = channel();
        let mut watcher = Watcher::new(move |id| sender.send(id).unwrap());
        assert!(watcher.set(&[(7, folder.path().to_path_buf())]).is_empty());

        std::fs::write(folder.path().join("wood/build.log"), "1").unwrap();
        assert!(heard.recv_timeout(QUIET * 2).is_err());
        std::fs::write(folder.path().join("wood/oak.png"), "1").unwrap();
        assert_eq!(heard.recv_timeout(QUIET * 4), Ok(7));
    }

    /// Set LARGE_FOLDER to a folder with very many files.
    #[test]
    #[ignore = "needs a large folder"]
    fn watching_starts_at_once() {
        let folder = PathBuf::from(std::env::var("LARGE_FOLDER").unwrap());
        let mut watcher = Watcher::new(|_| {});
        let start = Instant::now();
        assert!(watcher.set(&[(1, folder)]).is_empty());
        let took = start.elapsed();
        println!("took {took:?}");
        assert!(took < Duration::from_secs(1), "took {took:?}");
    }
}
