//! The migration's commands (`accounts-contract.md`): the owner chooses the folder through the
//! system's chooser, and the migration reads only that folder.

use tauri::ipc::Channel;
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

use crate::context::accounts::api::Accounts;
use crate::context::accounts::domain::Language;
use crate::context::categories::api::Categories;
use crate::context::payees::api::Payees;
use crate::context::transactions::api::Transactions;
use crate::logging;
use crate::unit_of_work::Storage;
use crate::use_cases::migration::answers::MigrationAnswers;
use crate::use_cases::migration::folder::MigrationFolder;
use crate::use_cases::migration::preview::MigrationPreview;
use crate::use_cases::migration::{MigrationError, MigrationProgress, MigrationResult};

/// Opens the system's folder chooser (IMV-020); the folder chosen becomes the migration's, and is
/// returned as the owner reads it. None when the owner chooses none. It cannot fail; the
/// `Result` is Tauri's form for an async command that borrows its state.
#[tauri::command(rename_all = "snake_case")]
pub async fn choose_migration_folder(
    app: AppHandle,
    folder: State<'_, MigrationFolder>,
) -> Result<Option<String>, MigrationError> {
    let (sender, receiver) = tokio::sync::oneshot::channel();
    app.dialog().file().pick_folder(move |picked| {
        let _ = sender.send(picked);
    });
    let picked = match receiver.await {
        Ok(picked) => picked,
        Err(_) => {
            tracing::warn!(target: logging::MIGRATION, "the folder chooser closed without an answer");
            None
        }
    };
    let Some(picked) = picked else {
        return Ok(None);
    };
    let Ok(path) = picked.into_path() else {
        // The path itself is the owner's: never in the log.
        tracing::warn!(target: logging::MIGRATION, "the folder chosen is not a folder of the disk");
        return Ok(None);
    };
    let shown = path.display().to_string();
    folder.choose(path);
    Ok(Some(shown))
}

/// What the migration of the chosen folder would bring (IMP-018), sending how many account
/// exports it has read on `on_progress` (IMP-140); it saves nothing. What it read is what
/// `preview_migration_answers` plans, and what `migrate_former_software` accepts (IMP-022).
#[tauri::command(rename_all = "snake_case")]
#[expect(
    clippy::too_many_arguments,
    reason = "a command receives each service it uses as its own managed state"
)]
pub async fn preview_migration(
    storage: State<'_, Storage>,
    accounts: State<'_, Accounts>,
    categories: State<'_, Categories>,
    payees: State<'_, Payees>,
    transactions: State<'_, Transactions>,
    folder: State<'_, MigrationFolder>,
    language: Language,
    on_progress: Channel<MigrationProgress>,
) -> Result<MigrationPreview, MigrationError> {
    let Some(chosen) = folder.chosen() else {
        return Err(MigrationError::NoFolderChosen);
    };
    let today = jiff::ZonedDateTime::now().date();
    let domains = super::Domains {
        storage: &storage,
        accounts: &accounts,
        categories: &categories,
        payees: &payees,
        transactions: &transactions,
    };
    let (preview, read) =
        super::preview::preview_migration(domains, &chosen, language, today, |progress| {
            // A progress the window no longer hears changes nothing to the preview.
            let _ = on_progress.send(progress);
        })
        .await?;
    folder.previewed(&chosen, read);
    Ok(preview)
}

/// What the migration would bring with the owner's answers (IMP-018), from what
/// `preview_migration` read in the chosen folder: it reads no file and saves nothing.
#[tauri::command(rename_all = "snake_case")]
#[expect(
    clippy::too_many_arguments,
    reason = "a command receives each service it uses as its own managed state"
)]
pub async fn preview_migration_answers(
    storage: State<'_, Storage>,
    accounts: State<'_, Accounts>,
    categories: State<'_, Categories>,
    payees: State<'_, Payees>,
    transactions: State<'_, Transactions>,
    folder: State<'_, MigrationFolder>,
    language: Language,
    answers: MigrationAnswers,
) -> Result<MigrationPreview, MigrationError> {
    let Some((_, Some(read))) = folder.to_migrate() else {
        return Err(MigrationError::NoFolderChosen);
    };
    let today = jiff::ZonedDateTime::now().date();
    let domains = super::Domains {
        storage: &storage,
        accounts: &accounts,
        categories: &categories,
        payees: &payees,
        transactions: &transactions,
    };
    super::preview::preview_answers(domains, &read, &answers, language, today).await
}

/// Migrates the chosen folder as its preview read it (IMP-010 to IMP-390), with the owner's
/// answers, sending how many account exports it has brought on `on_progress` (IMP-140). `erase`:
/// the owner confirms that a Budgeo that is not empty is emptied first (IMP-014, IMP-016).
#[tauri::command(rename_all = "snake_case")]
#[expect(
    clippy::too_many_arguments,
    reason = "a command receives each service it uses as its own managed state"
)]
pub async fn migrate_former_software(
    storage: State<'_, Storage>,
    accounts: State<'_, Accounts>,
    categories: State<'_, Categories>,
    payees: State<'_, Payees>,
    transactions: State<'_, Transactions>,
    folder: State<'_, MigrationFolder>,
    language: Language,
    answers: MigrationAnswers,
    erase: bool,
    on_progress: Channel<MigrationProgress>,
) -> Result<MigrationResult, MigrationError> {
    let Some((chosen, previewed)) = folder.to_migrate() else {
        return Err(MigrationError::NoFolderChosen);
    };
    let today = jiff::ZonedDateTime::now().date();
    let domains = super::Domains {
        storage: &storage,
        accounts: &accounts,
        categories: &categories,
        payees: &payees,
        transactions: &transactions,
    };
    super::migrate_former_software(
        domains,
        super::MigrationRequest {
            folder: &chosen,
            previewed: previewed.as_deref(),
            answers: &answers,
            erase,
        },
        language,
        today,
        |progress| {
            // A progress the window no longer hears changes nothing to the migration.
            let _ = on_progress.send(progress);
        },
    )
    .await
}
