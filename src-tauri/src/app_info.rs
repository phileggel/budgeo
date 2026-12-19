use serde::Serialize;
use specta::Type;

/// The application's name and version, as the frontend shows them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct AppInfo {
    pub name: String,
    pub version: String,
}

impl AppInfo {
    fn current() -> Self {
        Self {
            name: "Budgeo".to_owned(),
            version: env!("CARGO_PKG_VERSION").to_owned(),
        }
    }
}

#[tauri::command]
pub fn app_info() -> AppInfo {
    AppInfo::current()
}

#[cfg(test)]
#[path = "app_info_tests.rs"]
mod tests;
