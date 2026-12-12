mod app_info;
pub mod changes;
pub mod context;
pub mod logging;
pub mod newer_version;
pub mod unit_of_work;
pub mod use_cases;

use std::error::Error;

use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use tauri::{Emitter, Manager};

pub use app_info::AppInfo;
use context::accounts::{
    api as accounts, repository::SqliteAccountsRepository, service::AccountsService,
};
use context::categories::{
    api as categories, repository::SqliteCategoriesRepository, service::CategoriesService,
};
use context::payees::{repository::SqlitePayeesRepository, service::PayeesService};
use context::transactions::{
    api as transactions, repository::SqliteTransactionsRepository, service::TransactionsService,
};
use newer_version::{NewerVersions, PluginReleases, api as newer};
use use_cases::payee_categories::{PayeeCategories, api as payee_categories};
use use_cases::payee_transactions::{PayeeTransactions, api as payee_transactions};
use use_cases::{
    account_balances::api as account_balances, account_transactions::api as account_transactions,
    first_start::api as first_start,
};

/// The database's file, in the application's data folder.
const DATABASE_FILE: &str = "budgeo.sqlite";

/// Opens the database in the application's data folder, creating it and applying the
/// migrations when needed.
async fn open_database(folder: std::path::PathBuf) -> Result<sqlx::SqlitePool, Box<dyn Error>> {
    std::fs::create_dir_all(&folder)?;
    let file = folder.join(DATABASE_FILE);
    let options = SqliteConnectOptions::new()
        .filename(&file)
        .create_if_missing(true)
        .foreign_keys(true);
    let pool = SqlitePoolOptions::new().connect_with(options).await?;
    sqlx::migrate!("./migrations").run(&pool).await?;
    keep_private(&folder, &file)?;
    Ok(pool)
}

/// The owner's data is readable by the owner only (on Windows, the per-user data folder
/// already is).
#[cfg(unix)]
fn keep_private(folder: &std::path::Path, file: &std::path::Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(folder, std::fs::Permissions::from_mode(0o700))?;
    std::fs::set_permissions(file, std::fs::Permissions::from_mode(0o600))
}

#[cfg(not(unix))]
fn keep_private(_folder: &std::path::Path, _file: &std::path::Path) -> std::io::Result<()> {
    Ok(())
}

/// Logs which step of the start failed and the kind of its error, never the error's message,
/// which could quote a stored value. The log starts first thing in `setup`: a failure before
/// it (a plugin, the window's context) only reaches `main.rs`'s message.
fn logged_start_failure(step: &'static str, error: &(dyn Error + 'static)) {
    let kind = if let Some(database) = error.downcast_ref::<sqlx::Error>() {
        logging::database_failure_kind(database)
    } else if error
        .downcast_ref::<sqlx::migrate::MigrateError>()
        .is_some()
    {
        "a migration failed".to_owned()
    } else if let Some(io) = error.downcast_ref::<std::io::Error>() {
        format!("input/output {:?}", io.kind())
    } else {
        "another failure".to_owned()
    };
    tracing::error!(target: logging::START, step, kind, "Budgeo could not start");
}

/// Starts Budgeo's window on the system webview (ADR-001).
pub fn run() -> Result<(), tauri::Error> {
    tauri::Builder::default()
        .runtime(tauri_runtime_wry::Wry::default())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            // Without a log, Budgeo still starts: the log only records failures.
            match app.path().app_log_dir() {
                Ok(folder) => {
                    if let Err(error) = logging::start(&folder) {
                        eprintln!("Budgeo's log cannot be written: {error}");
                    }
                }
                Err(error) => eprintln!("Budgeo's log folder cannot be found: {error}"),
            }
            let folder = app.path().app_data_dir().inspect_err(|error| {
                logged_start_failure("data folder", error);
            })?;
            let pool = tauri::async_runtime::block_on(open_database(folder))
                .inspect_err(|error| logged_start_failure("database", error.as_ref()))?;
            // ADR-002: the domains publish on the bus; one forwarder takes it to the window.
            let bus = changes::ChangeBus::default();
            let window = app.handle().clone();
            tauri::async_runtime::spawn(changes::forward(
                bus.subscribe(),
                changes::SPAN,
                move |batch| window.emit(changes::CHANGES, batch),
            ));
            app.manage(AccountsService::new(
                SqliteAccountsRepository::new(pool.clone()),
                bus.clone(),
            ));
            app.manage(CategoriesService::new(
                SqliteCategoriesRepository::new(pool.clone()),
                bus.clone(),
            ));
            app.manage(PayeesService::new(
                SqlitePayeesRepository::new(pool.clone()),
                bus.clone(),
            ));
            app.manage(TransactionsService::new(
                SqliteTransactionsRepository::new(pool.clone()),
                bus,
            ));
            app.manage(unit_of_work::Storage::new(pool));
            app.manage(PayeeCategories::default());
            app.manage(PayeeTransactions::default());
            app.manage(use_cases::import::folder::ImportFolder::default());
            app.manage(NewerVersions::new(PluginReleases::new(
                app.handle().clone(),
            )));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            app_info::app_info,
            newer::check_for_newer_version,
            newer::receive_newer_version,
            newer::install_newer_version,
            use_cases::import::api::get_import_folder,
            use_cases::import::api::choose_import_folder,
            use_cases::import::api::get_replace_offers,
            use_cases::import::api::import_former_software,
            first_start::prepare_first_start,
            account_balances::get_accounts,
            accounts::get_account_lists,
            accounts::create_account_group,
            accounts::rename_account_group,
            accounts::reorder_account_group,
            accounts::delete_account_group,
            accounts::create_bank,
            accounts::rename_bank,
            accounts::delete_bank,
            accounts::create_holder,
            accounts::rename_holder,
            accounts::delete_holder,
            accounts::create_account,
            accounts::check_account,
            accounts::change_account,
            accounts::reorder_account,
            accounts::close_account,
            accounts::reopen_account,
            categories::get_categories,
            categories::create_category,
            categories::rename_category,
            categories::reorder_category,
            categories::move_category,
            payee_categories::delete_category,
            payee_categories::get_payees,
            payee_categories::create_payee,
            payee_categories::change_payee,
            payee_transactions::merge_payee,
            payee_transactions::delete_payee,
            transactions::get_payment_methods,
            transactions::create_payment_method,
            transactions::rename_payment_method,
            transactions::delete_payment_method,
            account_transactions::get_account_transactions,
        ])
        .run(tauri::generate_context!())
}

#[cfg(test)]
mod start_tests {
    use super::*;
    use crate::logging::captured;

    #[test]
    fn test_failed_start_is_logged() {
        let error = sqlx::Error::Protocol("near 'Banque Zéphyr-4711'".to_owned());
        let log = captured(|| logged_start_failure("database", &error));
        assert!(log.contains("start"), "{log}");
        assert!(log.contains("database"), "{log}");
        assert!(!log.contains("Zéphyr"), "{log}");
    }
}

#[cfg(test)]
mod bindings {
    use crate::context::accounts::{domain, error};
    use crate::newer_version;

    /// Writes the frontend's copy of the backend's types (`just generate-types`); the
    /// harness fails when the committed copy differs.
    #[test]
    fn export_bindings() {
        let types = specta::Types::default()
            .register::<crate::AppInfo>()
            .register::<domain::Language>()
            .register::<domain::NewAccount>()
            .register::<domain::AccountValues>()
            .register::<domain::AccountsOverview>()
            .register::<domain::AccountLists>()
            .register::<domain::AccountGroupId>()
            .register::<domain::AccountId>()
            .register::<domain::BankId>()
            .register::<domain::HolderId>()
            .register::<error::AccountsError>()
            .register::<crate::changes::Changes>()
            .register::<crate::context::categories::domain::CategoryNode>()
            .register::<crate::context::categories::domain::Place>()
            .register::<crate::context::categories::error::CategoriesError>()
            .register::<crate::context::payees::domain::PayeeSummary>()
            .register::<crate::context::payees::domain::PayeeValues>()
            .register::<crate::context::payees::domain::PayeeId>()
            .register::<crate::context::payees::domain::DefaultCategoryId>()
            .register::<crate::context::payees::error::PayeesError>()
            .register::<crate::context::transactions::domain::PaymentMethodSummary>()
            .register::<crate::context::transactions::error::TransactionsError>()
            .register::<crate::use_cases::account_transactions::AccountTransactions>()
            .register::<newer_version::NewerVersion>()
            .register::<newer_version::DownloadProgress>()
            .register::<newer_version::NewerVersionError>()
            .register::<crate::use_cases::import::ImportResult>()
            .register::<crate::use_cases::import::ReplaceOffer>()
            .register::<crate::use_cases::import::ImportProgress>()
            .register::<crate::use_cases::import::ImportError>();
        specta_typescript::Typescript::default()
            .export_to("../src/bindings.ts", &types, specta_serde::Format)
            .expect("the bindings are written");
    }
}
