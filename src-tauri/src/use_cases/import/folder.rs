//! The import's folders (IMV-020, IMV-040, IMV-070, IMV-120): the one the owner chose, which
//! the import reads and no other, and the one of the last import.

use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

/// The import's folders since Budgeo started: the one the owner chose last, which the import
/// reads and no other, and the one of the last import (IMV-070).
#[derive(Default)]
pub struct ImportFolder(Mutex<Folders>);

#[derive(Default)]
struct Folders {
    chosen: Option<PathBuf>,
    imported: Option<PathBuf>,
}

impl ImportFolder {
    fn folders(&self) -> std::sync::MutexGuard<'_, Folders> {
        // A panic while a folder was being set leaves a whole path or none: still usable.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// IMV-070: the last import's folder, which becomes the import's again.
    pub(crate) fn reopened(&self) -> Option<PathBuf> {
        let mut folders = self.folders();
        let imported = folders.imported.clone();
        folders.chosen.clone_from(&imported);
        imported
    }

    pub(crate) fn choose(&self, folder: PathBuf) {
        self.folders().chosen = Some(folder);
    }

    pub(crate) fn chosen(&self) -> Option<PathBuf> {
        self.folders().chosen.clone()
    }

    /// IMV-070: a folder becomes the last import's once an import of it is over.
    pub(crate) fn imported(&self, folder: PathBuf) {
        self.folders().imported = Some(folder);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_imv070_no_import_yet_gives_no_folder() {
        let folder = ImportFolder::default();
        assert_eq!(folder.reopened(), None);
    }

    #[test]
    fn test_imv070_a_folder_chosen_and_left_is_dropped_on_reopening() {
        let folder = ImportFolder::default();
        folder.choose(PathBuf::from("a"));
        folder.imported(PathBuf::from("a"));
        folder.choose(PathBuf::from("b"));
        assert_eq!(folder.reopened(), Some(PathBuf::from("a")));
        assert_eq!(folder.chosen(), Some(PathBuf::from("a")));
    }

    #[test]
    fn test_imv120_nothing_chosen_since_budgeo_started_is_no_folder() {
        assert_eq!(ImportFolder::default().chosen(), None);
    }
}
