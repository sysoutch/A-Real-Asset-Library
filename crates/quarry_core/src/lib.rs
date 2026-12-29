//! Libraries of 3D assets: what is on disk, what it is, and how to find it.
//!
//! This crate only reads the user's files. It writes its own database and its
//! own picture cache, and copies assets into new folders when the user asks for it.

pub mod assets;
pub mod collections;
pub mod copies;
pub mod database;
mod error;
pub mod export;
pub mod formats;
pub mod identify;
pub mod libraries;
pub mod locate;
pub mod maps;
pub mod marks;
pub mod materials;
pub mod measured;
pub mod models;
pub mod pictures;
mod psd;
pub mod scan;
pub mod settings;
pub mod thumbs;
pub mod unity;
pub mod watch;
mod words;

pub use error::{Error, Result};

use std::time::{SystemTime, UNIX_EPOCH};

/// Milliseconds since 1970. Times before that become 0.
pub fn milliseconds(time: SystemTime) -> i64 {
    time.duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as i64)
}

pub fn now() -> i64 {
    milliseconds(SystemTime::now())
}
