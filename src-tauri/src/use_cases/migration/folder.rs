//! The migration's folder: the one the owner chose, which the migration reads and no other, and
//! what its files held when the preview read them (IMP-022).

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};

/// What the migration's files held, by file name: a digest of each, none for a file that could
/// not be opened. It lives no longer than Budgeo runs, so the digest need not outlive it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FolderContents(BTreeMap<OsString, Option<u64>>);

impl FolderContents {
    pub(super) fn add(&mut self, name: OsString, bytes: Option<&[u8]>) {
        let digest = bytes.map(|bytes| {
            let mut hasher = DefaultHasher::new();
            bytes.hash(&mut hasher);
            hasher.finish()
        });
        self.0.insert(name, digest);
    }
}

/// The folder the owner chose last, with what its last preview read; none of either at first.
#[derive(Default)]
pub struct MigrationFolder(Mutex<Chosen>);

#[derive(Default, Clone)]
struct Chosen {
    folder: Option<PathBuf>,
    previewed: Option<FolderContents>,
}

impl MigrationFolder {
    fn lock(&self) -> MutexGuard<'_, Chosen> {
        // A panic while a folder was being set leaves a whole path or none: still usable.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Another folder, or the same one chosen again: its preview is to be read.
    pub(crate) fn choose(&self, folder: PathBuf) {
        *self.lock() = Chosen {
            folder: Some(folder),
            previewed: None,
        };
    }

    pub(crate) fn chosen(&self) -> Option<PathBuf> {
        self.lock().folder.clone()
    }

    /// What the preview of `folder` read, unless the owner chose another one meanwhile.
    pub(crate) fn previewed(&self, folder: &PathBuf, contents: FolderContents) {
        let mut chosen = self.lock();
        if chosen.folder.as_ref() == Some(folder) {
            chosen.previewed = Some(contents);
        }
    }

    /// The folder to migrate with what its preview read; none of the latter when it has none.
    pub(crate) fn to_migrate(&self) -> Option<(PathBuf, Option<FolderContents>)> {
        let chosen = self.lock().clone();
        Some((chosen.folder?, chosen.previewed))
    }
}

#[cfg(test)]
#[path = "folder_tests.rs"]
mod tests;
