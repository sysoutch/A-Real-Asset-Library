//! Where the app keeps its own files.

use std::path::PathBuf;

use tauri::{AppHandle, Manager};

/// Set this to use another place, for tests and for a portable copy.
const OVERRIDE: &str = "ASSET_LIBRARY_DATA";

#[derive(Clone)]
pub struct Folders {
    pub data: PathBuf,
}

impl Folders {
    pub fn new(app: &AppHandle) -> tauri::Result<Self> {
        let data = match std::env::var_os(OVERRIDE) {
            Some(folder) => PathBuf::from(folder),
            None => app.path().app_local_data_dir()?,
        };
        Ok(Self { data })
    }

    pub fn database(&self) -> PathBuf {
        self.data.join("library.db")
    }

    /// Pictures out of models while they are imported.
    pub fn unpacked(&self) -> PathBuf {
        self.data.join("unpacked")
    }

    /// Files that other programs were started with.
    pub fn opened(&self) -> PathBuf {
        self.data.join("opened")
    }

    pub fn pictures(&self) -> PathBuf {
        self.data.join("pictures")
    }
}
