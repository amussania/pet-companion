//! Deleting everything on the device (X-02, rule 10; AV confirmed 2026-12-21): the whole database
//! file goes, not the rows in it, together with SQLite's side files.

use crate::error::StoreError;
use crate::store::Store;
use std::path::{Path, PathBuf};

fn remove_if_there(path: &Path) -> Result<(), StoreError> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(StoreError::Erase(e)),
    }
}

impl Store {
    /// Closes this store and removes its database file for good. This cannot be undone; the
    /// shell asks the person first.
    pub fn erase(self, path: &Path) -> Result<(), StoreError> {
        // Windows will not remove an open file, and Android should not have to.
        self.conn.close().map_err(|(_, e)| StoreError::Sqlite(e))?;
        Self::remove_files(path)
    }

    /// Removes a database file and its side files, whether or not they exist. Used by `erase`,
    /// and to finish a delete that was cut short.
    pub fn remove_files(path: &Path) -> Result<(), StoreError> {
        remove_if_there(path)?;
        for suffix in ["-journal", "-wal", "-shm"] {
            let mut side = path.as_os_str().to_owned();
            side.push(suffix);
            remove_if_there(&PathBuf::from(side))?;
        }
        Ok(())
    }
}
