//! The published versions, read and installed through Tauri's updater, which checks each
//! package's signature against the public key of `tauri.conf.json` (SHV-110).

use tauri::{AppHandle, Runtime};
use tauri_plugin_updater::{Error, Update, UpdaterExt};

use super::service::{ReleaseFailure, Releases};
use crate::logging;

/// The updater of the running application.
pub struct PluginReleases<R: Runtime> {
    app: AppHandle<R>,
}

impl<R: Runtime> PluginReleases<R> {
    pub fn new(app: AppHandle<R>) -> Self {
        Self { app }
    }
}

/// A signature that does not prove the package, or cannot be read, refuses it. These are
/// the updater's signature errors at `=3.0.0-alpha.3`; any other error is a failure to
/// receive or to install, which the window shows the same way (SHV-090).
fn is_signature(error: &Error) -> bool {
    matches!(
        error,
        Error::Minisign(_)
            | Error::Base64(_)
            | Error::SignatureUtf8(_)
            | Error::SignedVersionMismatch { .. }
            | Error::MissingSignedVersion
    )
}

/// Logs the updater's error behind `failure` (its message names an address or a version,
/// never the owner's data), and returns `failure`.
fn logged(operation: &'static str, failure: ReleaseFailure, error: &Error) -> ReleaseFailure {
    tracing::warn!(target: logging::NEWER_VERSION, operation, %error, "the updater failed");
    failure
}

impl<R: Runtime> Releases for PluginReleases<R> {
    type Release = Update;

    async fn newer(&self) -> Result<Option<(String, Update)>, ReleaseFailure> {
        let updater = self
            .app
            .updater()
            .map_err(|error| logged("check", ReleaseFailure::Unreachable, &error))?;
        match updater.check().await {
            Ok(found) => Ok(found.map(|update| (update.version.clone(), update))),
            Err(error) => Err(logged("check", ReleaseFailure::Unreachable, &error)),
        }
    }

    async fn receive(
        &self,
        release: &Update,
        on_chunk: &mut (dyn FnMut(u64, Option<u64>) + Send),
    ) -> Result<Vec<u8>, ReleaseFailure> {
        release
            .download(|chunk, total| on_chunk(chunk as u64, total), || {})
            .await
            .map_err(|error| {
                let failure = if is_signature(&error) {
                    ReleaseFailure::NotProven
                } else {
                    ReleaseFailure::NotReceived
                };
                logged("receive", failure, &error)
            })
    }

    fn install(&self, release: &Update, package: &[u8]) -> Result<(), ReleaseFailure> {
        release.install(package).map_err(|error| {
            let failure = if is_signature(&error) {
                ReleaseFailure::NotProven
            } else {
                ReleaseFailure::NotInstalled
            };
            logged("install", failure, &error)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logging::captured;

    #[test]
    fn test_updater_failure_is_logged_with_its_cause() {
        let mut failure = None;
        let log = captured(|| {
            failure = Some(logged(
                "receive",
                ReleaseFailure::NotReceived,
                &Error::Network("status 404".to_owned()),
            ))
        });
        assert_eq!(failure, Some(ReleaseFailure::NotReceived));
        assert!(log.contains("newer_version"), "{log}");
        assert!(log.contains("receive"), "{log}");
        assert!(log.contains("status 404"), "{log}");
    }
}
