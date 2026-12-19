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
