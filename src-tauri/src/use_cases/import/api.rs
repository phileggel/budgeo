//! The import's commands (`accounts-contract.md`): the owner chooses the folder through the
//! system's chooser, and the import reads only that folder.

use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

use tauri::ipc::Channel;
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

use crate::context::accounts::api::Accounts;
use crate::context::accounts::domain::Language;
use crate::logging;
use crate::use_cases::import::{ImportError, ImportProgress, ImportResult};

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
    fn reopened(&self) -> Option<PathBuf> {
        let mut folders = self.folders();
        let imported = folders.imported.clone();
        folders.chosen.clone_from(&imported);
        imported
    }

    fn choose(&self, folder: PathBuf) {
        self.folders().chosen = Some(folder);
    }

    fn chosen(&self) -> Option<PathBuf> {
        self.folders().chosen.clone()
    }

    /// IMV-070: a folder becomes the last import's once an import of it is over.
    fn imported(&self, folder: PathBuf) {
        self.folders().imported = Some(folder);
    }
}

/// The folder of the last import since Budgeo started, as the owner reads it, which becomes the
/// import's folder again: a folder chosen and left without importing is dropped (IMV-040,
/// IMV-070). None when nothing was imported since Budgeo started.
#[tauri::command(rename_all = "snake_case")]
pub fn get_import_folder(folder: State<'_, ImportFolder>) -> Option<String> {
    folder.reopened().map(|path| path.display().to_string())
}

/// Opens the system's folder chooser (IMV-020); the folder chosen becomes the import's, and is
/// returned as the owner reads it. None when the owner chooses none. It cannot fail; the
/// `Result` is Tauri's form for an async command that borrows its state.
#[tauri::command(rename_all = "snake_case")]
pub async fn choose_import_folder(
    app: AppHandle,
    folder: State<'_, ImportFolder>,
) -> Result<Option<String>, ImportError> {
    let (sender, receiver) = tokio::sync::oneshot::channel();
    app.dialog().file().pick_folder(move |picked| {
        let _ = sender.send(picked);
    });
    let picked = match receiver.await {
        Ok(picked) => picked,
        Err(_) => {
            tracing::warn!(target: logging::IMPORT, "the folder chooser closed without an answer");
            None
        }
    };
    let Some(picked) = picked else {
        return Ok(None);
    };
    let Ok(path) = picked.into_path() else {
        // The path itself is the owner's: never in the log.
        tracing::warn!(target: logging::IMPORT, "the folder chosen is not a folder of the disk");
        return Ok(None);
    };
    folder.choose(path.clone());
    Ok(Some(path.display().to_string()))
}

/// Imports the chosen folder's account groups and accounts (IMP-010 to IMP-140), sending how
/// far it has gone on `on_progress` (IMV-080).
#[tauri::command(rename_all = "snake_case")]
pub async fn import_former_software(
    accounts: State<'_, Accounts>,
    folder: State<'_, ImportFolder>,
    language: Language,
    on_progress: Channel<ImportProgress>,
) -> Result<ImportResult, ImportError> {
    let Some(chosen) = folder.chosen() else {
        return Err(ImportError::NoFolderChosen);
    };
    let today = chrono::Local::now().date_naive();
    let result = super::import_former_software(&accounts, &chosen, language, today, |progress| {
        // A progress the window no longer hears changes nothing to the import.
        let _ = on_progress.send(progress);
    })
    .await?;
    folder.imported(chosen);
    Ok(result)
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
