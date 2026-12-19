//! Checking, receiving and installing a newer version (SHV-100 to SHV-150), whatever the
//! source of the published versions.

use std::future::Future;
use std::sync::{Arc, Mutex, MutexGuard};

use serde::Serialize;
use specta::Type;

/// A version newer than the one Budgeo runs, as the window shows it (SHV-070).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct NewerVersion {
    pub version: String,
}

/// How much of the newer version has been received, from 0 to 100 (SHV-080).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
pub struct DownloadProgress {
    pub percent: u8,
}

/// Why checking, receiving or installing a newer version failed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type, thiserror::Error)]
#[serde(tag = "code", rename_all = "snake_case")]
pub enum NewerVersionError {
    /// The published versions could not be read (SHV-060).
    #[error("the published versions cannot be read")]
    Unreachable,
    /// No newer version was found to receive.
    #[error("no newer version is offered")]
    NoneOffered,
    /// The newer version could not be received whole (SHV-050).
    #[error("the newer version was not received whole")]
    NotReceived,
    /// The newer version's signature does not prove it was published for Budgeo (SHV-110).
    #[error("the newer version is not proven")]
    NotProven,
    /// Nothing was received to install (SHV-120).
    #[error("nothing was received to install")]
    NothingReceived,
    /// The installation could not start (SHV-050).
    #[error("the newer version could not be installed")]
    NotInstalled,
}

/// What the source of the published versions can fail with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReleaseFailure {
    Unreachable,
    NotReceived,
    NotProven,
    NotInstalled,
}

impl From<ReleaseFailure> for NewerVersionError {
    fn from(failure: ReleaseFailure) -> Self {
        match failure {
            ReleaseFailure::Unreachable => Self::Unreachable,
            ReleaseFailure::NotReceived => Self::NotReceived,
            ReleaseFailure::NotProven => Self::NotProven,
            ReleaseFailure::NotInstalled => Self::NotInstalled,
        }
    }
}

/// Where the published versions come from: the updater, or a test double.
pub trait Releases: Send + Sync {
    /// A published version, as the source needs it to receive and install it.
    type Release: Send + Sync;

    /// The version newer than the running one, with its number, or none.
    fn newer(
        &self,
    ) -> impl Future<Output = Result<Option<(String, Self::Release)>, ReleaseFailure>> + Send;

    /// Receives `release` whole, reporting each chunk's size and the total when known; the
    /// package comes back only once its signature proves it (SHV-110).
    fn receive(
        &self,
        release: &Self::Release,
        on_chunk: &mut (dyn FnMut(u64, Option<u64>) + Send),
    ) -> impl Future<Output = Result<Vec<u8>, ReleaseFailure>> + Send;

    /// Installs a received package; on Windows, Budgeo closes and starts again on it.
    fn install(&self, release: &Self::Release, package: &[u8]) -> Result<(), ReleaseFailure>;
}

/// A received package, with the release it was received for: the two are installed
/// together.
type Received<R> = (Arc<R>, Vec<u8>);

/// The newer version found when Budgeo started, and the package received for it.
pub struct NewerVersions<S: Releases> {
    source: S,
    offered: Mutex<Option<Arc<S::Release>>>,
    received: Mutex<Option<Received<S::Release>>>,
}

/// A lock that a panic elsewhere left poisoned still holds a usable value.
fn held<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// The share of `total` that `received` bytes make, from 0 to 100; 0 while the total is
/// unknown.
pub(crate) fn percent(received: u64, total: Option<u64>) -> u8 {
    match total {
        Some(total) if total > 0 => {
            let share = received.min(total).saturating_mul(100) / total;
            u8::try_from(share).unwrap_or(100)
        }
        _ => 0,
    }
}

impl<S: Releases> NewerVersions<S> {
    pub fn new(source: S) -> Self {
        Self {
            source,
            offered: Mutex::new(None),
            received: Mutex::new(None),
        }
    }

    /// Whether a newer version is published (SHV-100); the one found is kept to receive.
    pub async fn check(&self) -> Result<Option<NewerVersion>, NewerVersionError> {
        let found = self.source.newer().await?;
        Ok(found.map(|(version, release)| {
            // A package received for an earlier offer never pairs with this one.
            *held(&self.received) = None;
            *held(&self.offered) = Some(Arc::new(release));
            NewerVersion { version }
        }))
    }

    /// Receives the newer version found by `check`, reporting each new percentage (SHV-080).
    pub async fn receive(
        &self,
        mut on_progress: impl FnMut(DownloadProgress) + Send,
    ) -> Result<(), NewerVersionError> {
        let release = held(&self.offered)
            .clone()
            .ok_or(NewerVersionError::NoneOffered)?;
        *held(&self.received) = None;
        let mut so_far = 0_u64;
        let mut shown = None;
        let mut on_chunk = |chunk: u64, total: Option<u64>| {
            so_far = so_far.saturating_add(chunk);
            let now = percent(so_far, total);
            if shown != Some(now) {
                shown = Some(now);
                on_progress(DownloadProgress { percent: now });
            }
        };
        let package = self.source.receive(&release, &mut on_chunk).await?;
        *held(&self.received) = Some((release, package));
        Ok(())
    }

    /// Installs the package `receive` kept (SHV-140); nothing is installed before it (SHV-120).
    pub fn install(&self) -> Result<(), NewerVersionError> {
        let (release, package) = held(&self.received)
            .take()
            .ok_or(NewerVersionError::NothingReceived)?;
        Ok(self.source.install(&release, &package)?)
    }
}

#[cfg(test)]
#[path = "service_tests.rs"]
mod tests;
