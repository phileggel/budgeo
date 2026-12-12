//! The import's commands (`accounts-contract.md`): the owner chooses the folder through the
//! system's chooser, and the import reads only that folder.

use tauri::ipc::Channel;
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

use crate::context::accounts::api::Accounts;
use crate::context::accounts::domain::AccountId;
use crate::context::accounts::domain::Language;
use crate::context::categories::api::Categories;
use crate::context::payees::api::Payees;
use crate::context::transactions::api::Transactions;
use crate::logging;
use crate::unit_of_work::Storage;
use crate::use_cases::import::folder::ImportFolder;
use crate::use_cases::import::{ImportError, ImportProgress, ImportResult, ReplaceOffer};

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

/// The accounts the import of the chosen folder asks about (IMP-225), read as the import reads
/// the folder, sending how far it has gone on `on_progress` (IMV-080); it saves nothing.
#[tauri::command(rename_all = "snake_case")]
#[expect(
    clippy::too_many_arguments,
    reason = "a command receives each service it uses as its own managed state"
)]
pub async fn get_replace_offers(
    storage: State<'_, Storage>,
    accounts: State<'_, Accounts>,
    categories: State<'_, Categories>,
    payees: State<'_, Payees>,
    transactions: State<'_, Transactions>,
    folder: State<'_, ImportFolder>,
    language: Language,
    on_progress: Channel<ImportProgress>,
) -> Result<Vec<ReplaceOffer>, ImportError> {
    let Some(chosen) = folder.chosen() else {
        return Err(ImportError::NoFolderChosen);
    };
    let today = chrono::Local::now().date_naive();
    let domains = super::Domains {
        storage: &storage,
        accounts: &accounts,
        categories: &categories,
        payees: &payees,
        transactions: &transactions,
    };
    super::replace_offers(domains, &chosen, language, today, |progress| {
        let _ = on_progress.send(progress);
    })
    .await
}

/// Imports the chosen folder's account groups, accounts, category tree, payees and
/// transactions (IMP-010 to IMP-330), sending how far it has gone on `on_progress` (IMV-080).
#[tauri::command(rename_all = "snake_case")]
#[expect(
    clippy::too_many_arguments,
    reason = "a command receives each service it uses as its own managed state"
)]
pub async fn import_former_software(
    storage: State<'_, Storage>,
    accounts: State<'_, Accounts>,
    categories: State<'_, Categories>,
    payees: State<'_, Payees>,
    transactions: State<'_, Transactions>,
    folder: State<'_, ImportFolder>,
    language: Language,
    replaced: Vec<AccountId>,
    on_progress: Channel<ImportProgress>,
) -> Result<ImportResult, ImportError> {
    let Some(chosen) = folder.chosen() else {
        return Err(ImportError::NoFolderChosen);
    };
    let today = chrono::Local::now().date_naive();
    let domains = super::Domains {
        storage: &storage,
        accounts: &accounts,
        categories: &categories,
        payees: &payees,
        transactions: &transactions,
    };
    let result =
        super::import_former_software(domains, &chosen, language, today, &replaced, |progress| {
            // A progress the window no longer hears changes nothing to the import.
            let _ = on_progress.send(progress);
        })
        .await?;
    folder.imported(chosen);
    Ok(result)
}
