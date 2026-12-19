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
#[path = "mod_tests.rs"]
mod tests;
