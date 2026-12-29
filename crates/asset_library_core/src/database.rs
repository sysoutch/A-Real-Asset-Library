//! Opening the database and bringing it to the newest schema.

use std::path::Path;
use std::time::Duration;

use rusqlite::{Connection, TransactionBehavior};

use crate::{Error, Result};

/// One file for each version of the schema, oldest first. Never change one
/// that was released, add another.
const MIGRATIONS: &[&str] = &[
    include_str!("../migrations/0001_foundation.sql"),
    include_str!("../migrations/0002_intelligence.sql"),
    include_str!("../migrations/0003_viewer.sql"),
    include_str!("../migrations/0004_organization.sql"),
    include_str!("../migrations/0005_programs.sql"),
    include_str!("../migrations/0006_turned.sql"),
    include_str!("../migrations/0007_forgetting.sql"),
];

/// How long to wait while another connection writes.
const PATIENCE: Duration = Duration::from_secs(15);

/// Up to so much of the database stays in memory, in KiB. With the 2 MB that are usual,
/// questions about a large library read the same pages from the disk again and again.
const CACHE: i64 = 64 * 1024;

pub fn open(path: &Path) -> Result<Connection> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)
            .map_err(|error| Error::file("create the folder", folder, error))?;
    }
    prepare(Connection::open(path)?)
}

pub fn open_in_memory() -> Result<Connection> {
    prepare(Connection::open_in_memory()?)
}

fn prepare(mut connection: Connection) -> Result<Connection> {
    connection.busy_timeout(PATIENCE)?;
    connection.pragma_update(None, "journal_mode", "WAL")?;
    connection.pragma_update(None, "synchronous", "NORMAL")?;
    connection.pragma_update(None, "foreign_keys", true)?;
    connection.pragma_update(None, "temp_store", "MEMORY")?;
    // Less than zero means KiB and not pages.
    connection.pragma_update(None, "cache_size", -CACHE)?;
    // Whoever starts with reading cannot write any more once another connection did,
    // and fails at once, without waiting. So all of them ask for writing at the start.
    connection.set_transaction_behavior(TransactionBehavior::Immediate);
    migrate(&mut connection)?;
    Ok(connection)
}

fn migrate(connection: &mut Connection) -> Result<()> {
    let version: usize = connection.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    if version > MIGRATIONS.len() {
        return Err(Error::Invalid(
            "This library was made by a newer version of A Real Asset Library. Update the app to open it.".into(),
        ));
    }
    for (index, sql) in MIGRATIONS.iter().enumerate().skip(version) {
        let step = connection.transaction()?;
        step.execute_batch(sql)?;
        step.pragma_update(None, "user_version", index + 1)?;
        step.commit()?;
    }
    Ok(())
}
