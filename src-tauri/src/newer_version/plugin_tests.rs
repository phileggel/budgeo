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
