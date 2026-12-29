//! What the running app holds on to.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

use asset_library_core::unity::{Dress, Index};
use asset_library_core::watch::Watcher;
use asset_library_core::{assets, database, libraries, models, settings, Result};
use rusqlite::Connection;
use tauri::AppHandle;

use crate::folders::Folders;
use crate::pictures::Workers;
use crate::scanner::Scanner;

/// With the time of the scan that it is good for.
type Pack = (Option<i64>, Arc<OnceLock<Index>>);

const WATCH: &str = "watch";

pub struct App {
    pub folders: Folders,
    pub scanner: Arc<Scanner>,
    pub workers: Workers,
    pub stop_export: AtomicBool,
    pub stop_import: AtomicBool,
    db: Mutex<Connection>,
    counting: Mutex<Connection>,
    watcher: Mutex<Watcher>,
    /// What Unity packs say about their models, per root. Built when first needed.
    packs: Mutex<HashMap<i64, Pack>>,
}

impl App {
    pub fn start(handle: &AppHandle) -> std::result::Result<Self, Box<dyn std::error::Error>> {
        let folders = Folders::new(handle)?;
        let db = database::open(&folders.database())?;
        let counting = database::open(&folders.database())?;
        // Left from the last time. Whatever a program still has open stays until the next.
        std::fs::remove_dir_all(folders.unpacked()).ok();
        std::fs::remove_dir_all(folders.opened()).ok();
        let scanner = Scanner::start(handle.clone(), folders.database());
        let on_change = scanner.clone();
        Ok(Self {
            workers: Workers::start(folders.clone()),
            folders,
            stop_export: AtomicBool::new(false),
            stop_import: AtomicBool::new(false),
            db: Mutex::new(db),
            counting: Mutex::new(counting),
            watcher: Mutex::new(Watcher::new(move |root| on_change.add(root, false))),
            scanner,
            packs: Mutex::default(),
        })
    }

    /// The connection of the commands. The scanner has its own, so a scan does
    /// not hold this one up.
    pub fn db(&self) -> MutexGuard<'_, Connection> {
        self.db.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A connection only for counting, which takes longer than all else in a large
    /// library. The lists do not have to wait for it.
    pub fn counting(&self) -> MutexGuard<'_, Connection> {
        self.counting.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The links between the files of a Unity pack.
    pub fn pack(&self, root: i64, path: &Path, scanned: Option<i64>) -> Arc<OnceLock<Index>> {
        let own = {
            let mut packs = self.packs.lock().unwrap_or_else(PoisonError::into_inner);
            let entry = packs.entry(root).or_default();
            if entry.0 != scanned {
                *entry = (scanned, Arc::default());
            }
            entry.1.clone()
        };
        // Whoever comes second waits for the first, without holding other roots up.
        own.get_or_init(|| Index::of(path));
        own
    }

    /// The materials that a Unity pack has for a model in it.
    pub fn dress(&self, id: i64) -> Result<Vec<Dress>> {
        let (root_id, root, path, scanned) = assets::place(&self.db(), id)?;
        // Only models that Unity has seen have this file.
        if !std::fs::exists(format!("{}.meta", path.display())).unwrap_or(false) {
            return Ok(Vec::new());
        }
        let pack = self.pack(root_id, &root, scanned);
        let names = models::material_names(&path).unwrap_or_default();
        Ok(pack.get().map(|index| index.dress(&root, &path, &names)).unwrap_or_default())
    }

    fn roots(&self) -> Result<Vec<(i64, PathBuf)>> {
        let libraries = libraries::all(&self.db())?;
        let roots = libraries.into_iter().flat_map(|library| library.roots);
        Ok(roots.map(|root| (root.id, PathBuf::from(root.path))).collect())
    }

    /// Finds what changed while the app was closed.
    pub fn scan_all_at_start(&self) {
        for (id, _) in self.roots().unwrap_or_default() {
            self.scanner.add(id, false);
        }
    }

    pub fn is_watching(&self) -> Result<bool> {
        Ok(settings::get(&self.db(), WATCH)?.as_deref() != Some("off"))
    }

    pub fn set_watching(&self, on: bool) -> Result<()> {
        settings::set(&self.db(), WATCH, if on { "on" } else { "off" })?;
        self.renew_watches()
    }

    /// Call this after folders were added, moved or removed.
    pub fn renew_watches(&self) -> Result<()> {
        // Before asking for the folders, so that whoever comes last also knows best.
        let mut watcher = self.watcher.lock().unwrap_or_else(PoisonError::into_inner);
        let roots = match self.is_watching()? {
            true => self.roots()?,
            false => Vec::new(),
        };
        // A folder that cannot be watched is still scanned at each start.
        for error in watcher.set(&roots) {
            eprintln!("{error}");
        }
        Ok(())
    }
}
