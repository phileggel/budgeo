use super::*;

#[test]
fn test_captured_holds_what_was_logged_and_its_target() {
    let log = captured(|| tracing::error!(target: STORAGE, "a database call failed"));
    assert!(log.contains("storage"), "{log}");
    assert!(log.contains("a database call failed"), "{log}");
}

#[test]
fn test_failure_kind_names_a_database_failure_by_its_kind_and_any_other_by_its_form() {
    assert_eq!(failure_kind(&sqlx::Error::RowNotFound), "no row found");
    assert_eq!(failure_kind(&"a plan refused"), "\"a plan refused\"");
}
