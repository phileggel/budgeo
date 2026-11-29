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
mod tests {
    use super::*;

    /// A source of published versions whose answers the test sets (invented data).
    #[derive(Default)]
    struct FakeReleases {
        newer: Option<Result<Option<String>, ReleaseFailure>>,
        chunks: Vec<u64>,
        total: Option<u64>,
        received: Option<Result<Vec<u8>, ReleaseFailure>>,
        install: Option<Result<(), ReleaseFailure>>,
        installed: Mutex<Vec<(String, Vec<u8>)>>,
    }

    impl Releases for FakeReleases {
        type Release = String;

        async fn newer(&self) -> Result<Option<(String, String)>, ReleaseFailure> {
            self.newer
                .clone()
                .unwrap_or(Ok(None))
                .map(|found| found.map(|version| (version.clone(), version)))
        }

        async fn receive(
            &self,
            _release: &String,
            on_chunk: &mut (dyn FnMut(u64, Option<u64>) + Send),
        ) -> Result<Vec<u8>, ReleaseFailure> {
            for chunk in &self.chunks {
                on_chunk(*chunk, self.total);
            }
            self.received.clone().unwrap_or(Ok(vec![1, 2, 3]))
        }

        fn install(&self, release: &String, package: &[u8]) -> Result<(), ReleaseFailure> {
            self.install.unwrap_or(Ok(()))?;
            held(&self.installed).push((release.clone(), package.to_vec()));
            Ok(())
        }
    }

    fn versions(source: FakeReleases) -> NewerVersions<FakeReleases> {
        NewerVersions::new(source)
    }

    #[test]
    fn test_percent_of_a_known_total_is_rounded_down_and_capped_at_100() {
        assert_eq!(percent(0, Some(200)), 0);
        assert_eq!(percent(84, Some(200)), 42);
        assert_eq!(percent(199, Some(200)), 99);
        assert_eq!(percent(200, Some(200)), 100);
        assert_eq!(percent(250, Some(200)), 100);
    }

    #[test]
    fn test_percent_of_an_unknown_or_empty_total_is_zero() {
        assert_eq!(percent(84, None), 0);
        assert_eq!(percent(84, Some(0)), 0);
    }

    #[tokio::test]
    async fn test_check_with_no_newer_version_returns_none_shv_020() {
        let versions = versions(FakeReleases::default());
        assert_eq!(versions.check().await, Ok(None));
    }

    #[tokio::test]
    async fn test_check_with_a_newer_version_returns_its_number_shv_020() {
        let versions = versions(FakeReleases {
            newer: Some(Ok(Some("0.3.0".to_owned()))),
            ..FakeReleases::default()
        });
        assert_eq!(
            versions.check().await,
            Ok(Some(NewerVersion {
                version: "0.3.0".to_owned()
            }))
        );
    }

    #[tokio::test]
    async fn test_check_that_cannot_be_made_is_unreachable_shv_060() {
        let versions = versions(FakeReleases {
            newer: Some(Err(ReleaseFailure::Unreachable)),
            ..FakeReleases::default()
        });
        assert_eq!(versions.check().await, Err(NewerVersionError::Unreachable));
    }

    #[tokio::test]
    async fn test_receive_reports_each_new_percentage_once_shv_080() {
        let versions = versions(FakeReleases {
            newer: Some(Ok(Some("0.3.0".to_owned()))),
            chunks: vec![50, 10, 40, 100],
            total: Some(200),
            ..FakeReleases::default()
        });
        versions.check().await.ok();
        let mut seen = Vec::new();
        let received = versions
            .receive(|progress| seen.push(progress.percent))
            .await;
        assert_eq!(received, Ok(()));
        assert_eq!(seen, vec![25, 30, 50, 100]);
    }

    #[tokio::test]
    async fn test_receive_before_a_newer_version_is_found_is_none_offered() {
        let versions = versions(FakeReleases::default());
        assert_eq!(
            versions.receive(|_| {}).await,
            Err(NewerVersionError::NoneOffered)
        );
    }

    #[tokio::test]
    async fn test_receive_not_proven_keeps_nothing_to_install_shv_110() {
        let versions = versions(FakeReleases {
            newer: Some(Ok(Some("0.3.0".to_owned()))),
            received: Some(Err(ReleaseFailure::NotProven)),
            ..FakeReleases::default()
        });
        versions.check().await.ok();
        assert_eq!(
            versions.receive(|_| {}).await,
            Err(NewerVersionError::NotProven)
        );
        assert_eq!(versions.install(), Err(NewerVersionError::NothingReceived));
        assert!(held(&versions.source.installed).is_empty());
    }

    #[tokio::test]
    async fn test_receive_not_whole_is_not_received_shv_050() {
        let versions = versions(FakeReleases {
            newer: Some(Ok(Some("0.3.0".to_owned()))),
            received: Some(Err(ReleaseFailure::NotReceived)),
            ..FakeReleases::default()
        });
        versions.check().await.ok();
        assert_eq!(
            versions.receive(|_| {}).await,
            Err(NewerVersionError::NotReceived)
        );
    }

    #[tokio::test]
    async fn test_install_before_anything_is_received_installs_nothing_shv_120() {
        let versions = versions(FakeReleases {
            newer: Some(Ok(Some("0.3.0".to_owned()))),
            ..FakeReleases::default()
        });
        versions.check().await.ok();
        assert_eq!(versions.install(), Err(NewerVersionError::NothingReceived));
        assert!(held(&versions.source.installed).is_empty());
    }

    #[tokio::test]
    async fn test_install_after_receive_installs_the_received_package_shv_140() {
        let versions = versions(FakeReleases {
            newer: Some(Ok(Some("0.3.0".to_owned()))),
            ..FakeReleases::default()
        });
        versions.check().await.ok();
        versions.receive(|_| {}).await.ok();
        assert_eq!(versions.install(), Ok(()));
        assert_eq!(
            *held(&versions.source.installed),
            vec![("0.3.0".to_owned(), vec![1, 2, 3])]
        );
    }

    #[tokio::test]
    async fn test_check_again_drops_the_package_received_for_the_earlier_offer() {
        let versions = versions(FakeReleases {
            newer: Some(Ok(Some("0.3.0".to_owned()))),
            ..FakeReleases::default()
        });
        versions.check().await.ok();
        versions.receive(|_| {}).await.ok();
        versions.check().await.ok();
        assert_eq!(versions.install(), Err(NewerVersionError::NothingReceived));
    }

    #[tokio::test]
    async fn test_install_that_cannot_start_is_not_installed_shv_050() {
        let versions = versions(FakeReleases {
            newer: Some(Ok(Some("0.3.0".to_owned()))),
            install: Some(Err(ReleaseFailure::NotInstalled)),
            ..FakeReleases::default()
        });
        versions.check().await.ok();
        versions.receive(|_| {}).await.ok();
        assert_eq!(versions.install(), Err(NewerVersionError::NotInstalled));
    }
}
