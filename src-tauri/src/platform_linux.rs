//! Linux implementation — this one really runs.
//!
//! - Menu registration: `~/.local/share/applications/<slug>.desktop`
//!   (this is what makes the app show up in the app menu / search).
//! - Desktop shortcut: `~/Desktop/<slug>.desktop` (+x, and best-effort
//!   `gio set metadata::trusted true` so GNOME shows it as launchable
//!   instead of a plain text file).
//! - The same .desktop content is used for both files.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

use crate::registry::RegisteredApp;

fn home_dir() -> Result<PathBuf, String> {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| "HOME 환경 변수를 찾을 수 없어.".to_string())
}

/// The .desktop file content (freedesktop spec).
fn desktop_content(app: &RegisteredApp) -> String {
    // Quote the exec path: paths with spaces must stay one argument.
    let exec = format!("\"{}\"", app.exec_path.replace('"', "\\\""));
    let icon = match &app.icon_path {
        Some(p) => p.clone(),
        // No icon picked: generic executable icon.
        None => "application-x-executable".to_string(),
    };
    format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Version=1.0\n\
         Name={name}\n\
         Comment={name} (PortaDesk로 등록됨)\n\
         Exec={exec}\n\
         Icon={icon}\n\
         Terminal=false\n\
         Categories=Utility;\n\
         StartupNotify=false\n",
        name = app.name,
        exec = exec,
        icon = icon,
    )
}

fn write_desktop_file(path: &PathBuf, app: &RegisteredApp) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("cannot create {parent:?}: {e}"))?;
    }
    fs::write(path, desktop_content(app)).map_err(|e| format!("cannot write {path:?}: {e}"))?;
    // Executable bit (Unix only): required for the desktop shortcut to launch.
    // cfg-gated so this file still compiles on Windows.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(path)
            .map_err(|e| e.to_string())?
            .permissions();
        perms.set_mode(0o755);
        fs::set_permissions(path, perms).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Create the menu entry and/or desktop shortcut.
/// Returns (menu_entry_path, desktop_entry_path) — each None if not requested.
#[cfg(target_os = "linux")]
pub fn create_shortcuts(
    app: &RegisteredApp,
) -> Result<(Option<String>, Option<String>), String> {
    let home = home_dir()?;
    let mut menu_path = None;
    let mut desktop_path = None;

    if app.menu_register {
        let path = home
            .join(".local/share/applications")
            .join(format!("{}.desktop", app.id));
        write_desktop_file(&path, app)?;
        menu_path = Some(path.to_string_lossy().to_string());
        // Tell the desktop to rescan the app list right away.
        let _ = Command::new("update-desktop-database")
            .arg(home.join(".local/share/applications"))
            .output();
    }

    if app.desktop_shortcut {
        let desktop_dir = home.join("Desktop");
        if !desktop_dir.exists() {
            // Some distros/locales use a different name (e.g. ~/바탕화면).
            // Fall back to xdg-user-dir if it exists.
            let alt = Command::new("xdg-user-dir")
                .arg("DESKTOP")
                .output()
                .ok()
                .and_then(|o| String::from_utf8(o.stdout).ok())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .map(PathBuf::from);
            let dir = alt.unwrap_or(desktop_dir);
            let path = dir.join(format!("{}.desktop", app.id));
            write_desktop_file(&path, app)?;
            // GNOME: mark trusted so it launches instead of opening as text.
            let _ = Command::new("gio")
                .args(["set", &path.to_string_lossy(), "metadata::trusted", "true"])
                .output();
            desktop_path = Some(path.to_string_lossy().to_string());
        } else {
            let path = desktop_dir.join(format!("{}.desktop", app.id));
            write_desktop_file(&path, app)?;
            let _ = Command::new("gio")
                .args(["set", &path.to_string_lossy(), "metadata::trusted", "true"])
                .output();
            desktop_path = Some(path.to_string_lossy().to_string());
        }
    }

    Ok((menu_path, desktop_path))
}

/// Delete the menu entry and desktop shortcut created by `create_shortcuts`.
#[cfg(target_os = "linux")]
pub fn remove_shortcuts(app: &RegisteredApp) -> Result<(), String> {
    if let Some(p) = &app.menu_entry_path {
        let _ = fs::remove_file(p);
    }
    if let Some(p) = &app.desktop_entry_path {
        let _ = fs::remove_file(p);
    }
    // Best effort: also remove by id in case the stored paths are stale.
    if let Ok(home) = home_dir() {
        let _ = fs::remove_file(
            home.join(".local/share/applications")
                .join(format!("{}.desktop", app.id)),
        );
        let _ = fs::remove_file(home.join("Desktop").join(format!("{}.desktop", app.id)));
    }
    Ok(())
}

// Non-Linux builds: compile-safe stubs (the registry never calls these there).
#[cfg(not(target_os = "linux"))]
pub fn create_shortcuts(
    _app: &RegisteredApp,
) -> Result<(Option<String>, Option<String>), String> {
    Err("Linux 전용 함수야.".to_string())
}

#[cfg(not(target_os = "linux"))]
pub fn remove_shortcuts(_app: &RegisteredApp) -> Result<(), String> {
    Err("Linux 전용 함수야.".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::RegisteredApp;

    fn sample_app() -> RegisteredApp {
        RegisteredApp {
            id: "my-cool-app".to_string(),
            name: "My Cool App".to_string(),
            exec_path: "/opt/apps/my cool app.AppImage".to_string(),
            icon_path: Some("/home/user/.local/share/icons/my-cool-app.png".to_string()),
            desktop_shortcut: true,
            menu_register: true,
            menu_entry_path: None,
            desktop_entry_path: None,
            created_at: 0,
        }
    }

    #[test]
    fn desktop_entry_has_required_keys() {
        let text = desktop_content(&sample_app());
        assert!(text.contains("[Desktop Entry]"));
        assert!(text.contains("Type=Application"));
        assert!(text.contains("Name=My Cool App"));
        // Exec path with a space must be quoted so it stays one argument.
        assert!(text.contains("Exec=\"/opt/apps/my cool app.AppImage\""));
        assert!(text.contains("Icon=/home/user/.local/share/icons/my-cool-app.png"));
        assert!(text.contains("Terminal=false"));
    }

    #[test]
    fn desktop_entry_without_icon_uses_fallback() {
        let mut app = sample_app();
        app.icon_path = None;
        let text = desktop_content(&app);
        assert!(text.contains("Icon=application-x-executable"));
    }
}
