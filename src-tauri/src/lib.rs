//! PortaDesk v0.1 — Tauri backend.
//!
//! Responsibilities:
//! - `register_app` / `list_apps` / `unregister_app`: the registry of apps
//!   the user turned into "real" desktop apps (stored as JSON in the app
//!   data directory).
//! - `pick_executable` / `pick_icon`: native file dialogs.
//! - Platform work is split into `platform_linux` and `platform_windows`
//!   so each OS gets a real implementation, not a stub.

mod platform_linux;
mod platform_windows;
mod registry;

use registry::{RegisterInput, RegisteredApp};
use tauri_plugin_dialog::DialogExt;

/// Which OS this binary is running on. The frontend shows the matching hints.
#[tauri::command]
fn get_platform() -> String {
    std::env::consts::OS.to_string()
}

/// Open a native file dialog and let the user pick an executable.
/// Windows: *.exe / Linux: any file (AppImage, ELF binary, shell script).
///
/// Uses `blocking_pick_file` inside `spawn_blocking`: the callback-based
/// `pick_file` cannot return a value to the frontend, and blocking the
/// async runtime worker while the user browses would stall other commands.
#[tauri::command]
async fn pick_executable(app: tauri::AppHandle) -> Option<String> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut builder = app.dialog().file();
        if cfg!(target_os = "windows") {
            builder = builder.add_filter("Executable", &["exe"]);
        }
        builder
            .blocking_pick_file()
            .and_then(|p| p.into_path().ok())
            .map(|p| p.to_string_lossy().to_string())
    })
    .await
    .ok()
    .flatten()
}

/// Open a native file dialog and let the user pick an icon image (optional).
#[tauri::command]
async fn pick_icon(app: tauri::AppHandle) -> Option<String> {
    tauri::async_runtime::spawn_blocking(move || {
        app.dialog()
            .file()
            .add_filter("Image", &["png", "jpg", "jpeg", "svg", "ico"])
            .blocking_pick_file()
            .and_then(|p| p.into_path().ok())
            .map(|p| p.to_string_lossy().to_string())
    })
    .await
    .ok()
    .flatten()
}

/// Register a portable app: create the menu entry / desktop shortcut and
/// remember it in the local registry.
#[tauri::command]
fn register_app(app: tauri::AppHandle, input: RegisterInput) -> Result<RegisteredApp, String> {
    registry::register_app(&app, input)
}

/// List all apps registered with PortaDesk.
#[tauri::command]
fn list_apps(app: tauri::AppHandle) -> Vec<RegisteredApp> {
    registry::list_apps(&app)
}

/// Unregister an app: delete its menu entry / desktop shortcut and remove
/// it from the local registry.
#[tauri::command]
fn unregister_app(app: tauri::AppHandle, id: String) -> Result<(), String> {
    registry::unregister_app(&app, &id)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            get_platform,
            pick_executable,
            pick_icon,
            register_app,
            list_apps,
            unregister_app,
        ])
        .run(tauri::generate_context!())
        .expect("error while running PortaDesk");
}
