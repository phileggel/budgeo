mod app_info;
pub mod context;
pub mod newer_version;

use std::error::Error;

use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use tauri::Manager;

pub use app_info::AppInfo;
use context::accounts::{
    api as accounts, repository::SqliteAccountsRepository, service::AccountsService,
};
use newer_version::{NewerVersions, PluginReleases, api as newer};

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

/// Starts Budgeo's window on the system webview (ADR-001).
pub fn run() -> Result<(), tauri::Error> {
    tauri::Builder::default()
        .runtime(tauri_runtime_wry::Wry::default())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let folder = app.path().app_data_dir()?;
            let pool = tauri::async_runtime::block_on(open_database(folder))?;
            app.manage(AccountsService::new(SqliteAccountsRepository::new(pool)));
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
            accounts::prepare_first_start,
            accounts::get_accounts,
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
            accounts::change_account,
            accounts::reorder_account,
            accounts::close_account,
            accounts::reopen_account,
        ])
        .run(tauri::generate_context!())
}

#[cfg(test)]
mod bindings {
    use crate::context::accounts::{api, domain, error};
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
            .register::<api::AccountsChanged>()
            .register::<newer_version::NewerVersion>()
            .register::<newer_version::DownloadProgress>()
            .register::<newer_version::NewerVersionError>();
        specta_typescript::Typescript::default()
            .export_to("../src/bindings.ts", &types, specta_serde::Format)
            .expect("the bindings are written");
    }
}
