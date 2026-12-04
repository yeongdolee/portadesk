//! Registry: the list of apps PortaDesk turned into desktop apps.
//!
//! Stored as JSON so it survives restarts:
//!   Linux / Windows: `<app_data_dir>/portadesk/registered.json`
//!   (Tauri `app_data_dir`, e.g. `~/.local/share/com.yeongdolee.portadesk/`)
//!
//! Icons the user picks are copied into `<app_data_dir>/portadesk/icons/`
//! so the entry keeps working even if the original icon file is moved.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use tauri::Manager;

use crate::platform_linux;
use crate::platform_windows;

/// What the frontend sends when the user hits "Register".
#[derive(Debug, Deserialize)]
pub struct RegisterInput {
    pub name: String,
    pub exec_path: String,
    pub icon_path: Option<String>,
    pub desktop_shortcut: bool,
    pub menu_register: bool,
}

/// One registered app, as shown in the UI and stored in registered.json.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegisteredApp {
    /// URL-safe id derived from the name, e.g. "my-cool-app".
    pub id: String,
    pub name: String,
    pub exec_path: String,
    /// Path of the icon copy inside the app data dir (None = no icon).
    pub icon_path: Option<String>,
    pub desktop_shortcut: bool,
    pub menu_register: bool,
    /// Where the menu entry lives, if one was created.
    pub menu_entry_path: Option<String>,
    /// Where the desktop shortcut lives, if one was created.
    pub desktop_entry_path: Option<String>,
    /// Unix timestamp (seconds) of registration.
    pub created_at: u64,
}

/// `my cool app!` -> `my-cool-app`
pub fn slugify(name: &str) -> String {
    let mut out = String::new();
    let mut last_dash = true; // collapse runs, trim leading dashes
    for ch in name.to_lowercase().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch);
            last_dash = false;
        } else if !last_dash {
            out.push('-');
            last_dash = true;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    if out.is_empty() {
        out.push_str("app");
    }
    out
}

fn data_dir<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("app data dir not available: {e}"))?
        .join("portadesk");
    fs::create_dir_all(&dir).map_err(|e| format!("cannot create {dir:?}: {e}"))?;
    Ok(dir)
}

fn registry_path<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> Result<PathBuf, String> {
    Ok(data_dir(app)?.join("registered.json"))
}

fn load<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> Vec<RegisteredApp> {
    let Ok(path) = registry_path(app) else {
        return Vec::new();
    };
    let Ok(text) = fs::read_to_string(path) else {
        return Vec::new();
    };
    serde_json::from_str(&text).unwrap_or_default()
}

fn save<R: tauri::Runtime>(app: &tauri::AppHandle<R>, apps: &[RegisteredApp]) -> Result<(), String> {
    let path = registry_path(app)?;
    let text = serde_json::to_string_pretty(apps).map_err(|e| e.to_string())?;
    fs::write(&path, text).map_err(|e| format!("cannot write {path:?}: {e}"))
}

pub fn list_apps<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> Vec<RegisteredApp> {
    load(app)
}

pub fn register_app<R: tauri::Runtime>(app: &tauri::AppHandle<R>, input: RegisterInput) -> Result<RegisteredApp, String> {
    let name = input.name.trim().to_string();
    if name.is_empty() {
        return Err("앱 이름을 입력해줘.".to_string());
    }
    let exec = input.exec_path.trim().to_string();
    if exec.is_empty() {
        return Err("실행 파일을 선택해줘.".to_string());
    }
    if !std::path::Path::new(&exec).exists() {
        return Err(format!("실행 파일을 찾을 수 없어: {exec}"));
    }
    if !input.desktop_shortcut && !input.menu_register {
        return Err("바탕화면 바로가기 / 메뉴 등록 중 하나는 켜야 해.".to_string());
    }

    let mut apps = load(app);
    let mut id = slugify(&name);
    if apps.iter().any(|a| a.id == id) {
        // Same name twice: my-app, my-app-2, my-app-3 ...
        let mut n = 2;
        while apps.iter().any(|a| a.id == format!("{id}-{n}")) {
            n += 1;
        }
        id = format!("{id}-{n}");
    }

    // Copy the icon into the app data dir so the entry survives moves.
    let icon_path = match &input.icon_path {
        Some(src) if !src.trim().is_empty() => {
            let src_path = std::path::Path::new(src.trim());
            if src_path.exists() {
                let icons_dir = data_dir(app)?.join("icons");
                fs::create_dir_all(&icons_dir)
                    .map_err(|e| format!("cannot create {icons_dir:?}: {e}"))?;
                let ext = src_path
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("png");
                let dest = icons_dir.join(format!("{id}.{ext}"));
                fs::copy(src_path, &dest)
                    .map_err(|e| format!("아이콘 복사 실패: {e}"))?;
                Some(dest.to_string_lossy().to_string())
            } else {
                None
            }
        }
        _ => None,
    };

    let mut entry = RegisteredApp {
        id: id.clone(),
        name: name.clone(),
        exec_path: exec,
        icon_path,
        desktop_shortcut: input.desktop_shortcut,
        menu_register: input.menu_register,
        menu_entry_path: None,
        desktop_entry_path: None,
        created_at: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0),
    };

    // Platform work: create the real menu entry / shortcut files.
    let (menu_path, desktop_path) = if cfg!(target_os = "windows") {
        platform_windows::create_shortcuts(&entry)?
    } else if cfg!(target_os = "linux") {
        platform_linux::create_shortcuts(&entry)?
    } else {
        return Err("이 OS에서는 아직 지원하지 않아 (Windows / Linux만).".to_string());
    };
    entry.menu_entry_path = menu_path;
    entry.desktop_entry_path = desktop_path;

    apps.push(entry.clone());
    save(app, &apps)?;
    Ok(entry)
}

pub fn unregister_app<R: tauri::Runtime>(app: &tauri::AppHandle<R>, id: &str) -> Result<(), String> {
    let mut apps = load(app);
    let Some(pos) = apps.iter().position(|a| a.id == id) else {
        return Err(format!("등록된 앱을 찾을 수 없어: {id}"));
    };
    let entry = apps.remove(pos);

    if cfg!(target_os = "windows") {
        platform_windows::remove_shortcuts(&entry)?;
    } else if cfg!(target_os = "linux") {
        platform_linux::remove_shortcuts(&entry)?;
    }

    // Delete the copied icon too.
    if let Some(icon) = &entry.icon_path {
        let _ = fs::remove_file(icon);
    }
    save(app, &apps)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Regression test for the v0.1.0 bug: the frontend sent camelCase keys
    /// (execPath, iconPath, ...) but RegisterInput expects snake_case, so
    /// every registration from the UI failed with
    /// "missing field `exec_path`". The frontend now sends snake_case;
    /// this test pins the wire format so it can't silently drift again.
    #[test]
    fn register_input_matches_frontend_payload() {
        let json = r#"{"name":"PortaDesk","exec_path":"C:\\Apps\\PortaDesk\\portadesk.exe","icon_path":null,"desktop_shortcut":true,"menu_register":true}"#;
        let input: RegisterInput =
            serde_json::from_str(json).expect("frontend payload must deserialize");
        assert_eq!(input.name, "PortaDesk");
        assert_eq!(input.exec_path, "C:\\Apps\\PortaDesk\\portadesk.exe");
        assert_eq!(input.icon_path, None);
        assert!(input.desktop_shortcut);
        assert!(input.menu_register);
    }

    #[test]
    fn slugify_basics() {
        assert_eq!(slugify("My Cool App"), "my-cool-app");
        assert_eq!(slugify("  spaces  & stuff! "), "spaces-stuff");
        assert_eq!(slugify("한글 앱"), "app"); // non-ASCII is dropped, falls back
        assert_eq!(slugify("a--b___c"), "a-b-c");
        assert_eq!(slugify(""), "app");
        assert_eq!(slugify("UPPER_case.exe"), "upper-case-exe");
    }

    /// End-to-end on Linux with a fake HOME: register a dummy executable,
    /// check the real .desktop files + registry JSON appear, then unregister
    /// and check everything is gone again.
    /// This exercises the exact code path the `register_app` Tauri command uses.
    #[test]
    #[cfg(target_os = "linux")]
    fn register_unregister_end_to_end() {
        use std::os::unix::fs::PermissionsExt;

        let home = std::env::temp_dir().join("portadesk-e2e-test");
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join("Desktop")).unwrap();

        // Fake executable + fake icon.
        let fake_exe = home.join("fake-app.AppImage");
        std::fs::write(&fake_exe, b"#!/bin/sh\necho hi\n").unwrap();
        std::fs::set_permissions(&fake_exe, std::fs::Permissions::from_mode(0o755)).unwrap();
        let fake_icon = home.join("icon.png");
        std::fs::write(&fake_icon, b"\x89PNG\r\n\x1a\n").unwrap();

        let old_home = std::env::var("HOME").ok();
        std::env::set_var("HOME", &home);

        let app = tauri::test::mock_app();
        let handle = app.handle().clone();

        let input = RegisterInput {
            name: "Test App".to_string(),
            exec_path: fake_exe.to_string_lossy().to_string(),
            icon_path: Some(fake_icon.to_string_lossy().to_string()),
            desktop_shortcut: true,
            menu_register: true,
        };
        let registered = register_app(&handle, input).expect("register should succeed");
        assert_eq!(registered.id, "test-app");

        // Real .desktop files exist and look right.
        let menu = registered.menu_entry_path.clone().expect("menu entry");
        let desk = registered.desktop_entry_path.clone().expect("desktop entry");
        assert!(menu.ends_with(".local/share/applications/test-app.desktop"), "{menu}");
        assert!(desk.ends_with("Desktop/test-app.desktop"), "{desk}");
        for p in [&menu, &desk] {
            let text = std::fs::read_to_string(p).unwrap();
            assert!(text.contains("Name=Test App"), "{p}");
            assert!(text.contains(&fake_exe.to_string_lossy().to_string()), "{p}");
        }
        // Registry round-trip.
        let listed = list_apps(&handle);
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].name, "Test App");

        unregister_app(&handle, "test-app").expect("unregister should succeed");
        assert!(!std::path::Path::new(&menu).exists(), "menu entry removed");
        assert!(!std::path::Path::new(&desk).exists(), "desktop entry removed");
        assert!(list_apps(&handle).is_empty());

        match old_home {
            Some(h) => std::env::set_var("HOME", h),
            None => std::env::remove_var("HOME"),
        }
        let _ = std::fs::remove_dir_all(&home);
    }
}
