//! The view `shell`'s commands for a newer version (SHV-100 to SHV-140).

use tauri::ipc::Channel;
use tauri::{DynRuntime, State};

use super::plugin::PluginReleases;
use super::service::{DownloadProgress, NewerVersion, NewerVersionError, NewerVersions};

/// The newer versions the window's commands share, on the application's runtime.
pub type Versions = NewerVersions<PluginReleases<DynRuntime>>;

/// Whether a version newer than the running one is published (SHV-100).
#[tauri::command(rename_all = "snake_case")]
pub async fn check_for_newer_version(
    versions: State<'_, Versions>,
) -> Result<Option<NewerVersion>, NewerVersionError> {
    versions.check().await
}

/// Receives the newer version, sending each new percentage on `on_progress` (SHV-080); it
/// returns once the package is received whole and its signature proves it (SHV-110).
#[tauri::command(rename_all = "snake_case")]
pub async fn receive_newer_version(
    versions: State<'_, Versions>,
    on_progress: Channel<DownloadProgress>,
) -> Result<(), NewerVersionError> {
    versions
        .receive(|progress| {
            // A progress the window no longer hears changes nothing to the reception.
            let _ = on_progress.send(progress);
        })
        .await
}

/// Installs the received package: on Windows, Budgeo closes, the installer runs without a
/// question and Budgeo starts again on the newer version (SHV-140).
#[tauri::command(rename_all = "snake_case")]
pub fn install_newer_version(versions: State<'_, Versions>) -> Result<(), NewerVersionError> {
    versions.install()
}
