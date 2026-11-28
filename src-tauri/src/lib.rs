mod app_info;

pub use app_info::AppInfo;

/// Starts Budgeo's window on the system webview (ADR-001).
pub fn run() -> Result<(), tauri::Error> {
    tauri::Builder::default()
        .runtime(tauri_runtime_wry::Wry::default())
        .invoke_handler(tauri::generate_handler![app_info::app_info])
        .run(tauri::generate_context!())
}

#[cfg(test)]
mod bindings {
    /// Writes the frontend's copy of the core's types (`just generate-types`); the harness
    /// fails when the committed copy differs.
    #[test]
    fn export_bindings() {
        let types = specta::Types::default().register::<crate::AppInfo>();
        specta_typescript::Typescript::default()
            .export_to("../src/bindings.ts", &types, specta_serde::Format)
            .expect("the bindings are written");
    }
}
