//! A newer version of Budgeo: checked once when Budgeo starts, received when the owner
//! chooses Install, then installed (the view `shell`, SHV-090 to SHV-150).

pub mod api;
mod plugin;
mod service;

pub use plugin::PluginReleases;
pub use service::{
    DownloadProgress, NewerVersion, NewerVersionError, NewerVersions, ReleaseFailure, Releases,
};

#[cfg(test)]
mod config_tests {
    /// The updater reads the configuration from `tauri.conf.json`.
    fn updater_config() -> serde_json::Value {
        let config: serde_json::Value =
            serde_json::from_str(include_str!("../../tauri.conf.json")).expect("valid JSON");
        config["plugins"]["updater"].clone()
    }

    #[test]
    fn test_updater_config_carries_budgeos_public_key_shv_110() {
        use base64::Engine;
        let pubkey = updater_config()["pubkey"]
            .as_str()
            .expect("a public key")
            .to_owned();
        let decoded = base64::engine::general_purpose::STANDARD
            .decode(pubkey)
            .expect("base64");
        let text = String::from_utf8(decoded).expect("text");
        assert!(
            text.starts_with("untrusted comment: minisign public key: 77E2F4870C8B08BF\n"),
            "the key of ~/.tauri/budgeo.key, not another app's: {text}"
        );
    }

    #[test]
    fn test_updater_config_reads_the_latest_json_release_yml_attaches() {
        assert_eq!(
            updater_config()["endpoints"],
            serde_json::json!([
                "https://github.com/phileggel/budgeo/releases/latest/download/latest.json"
            ])
        );
    }

    #[test]
    fn test_updater_config_requires_the_signed_version_to_be_the_announced_one_shv_110() {
        // release.yml signs with `--app-version`: an older signed package can never be
        // served under a newer version number (#55).
        assert_eq!(updater_config()["requireSignedVersion"], true);
    }

    #[test]
    fn test_updater_config_installs_without_a_question_shv_140() {
        assert_eq!(updater_config()["windows"]["installMode"], "passive");
    }
}
