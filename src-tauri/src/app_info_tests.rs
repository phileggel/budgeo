use super::*;

#[test]
fn test_app_info_on_any_build_returns_budgeo_and_the_package_version() {
    assert_eq!(
        app_info(),
        AppInfo {
            name: "Budgeo".to_owned(),
            version: env!("CARGO_PKG_VERSION").to_owned(),
        }
    );
}
