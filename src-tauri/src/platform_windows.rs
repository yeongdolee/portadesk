//! Windows implementation — `.lnk` shortcuts via PowerShell + WScript.Shell.
//!
//! NOTE (important): this Linux VM cannot run or test the Windows code
//! below — there is no Windows here, no PowerShell, no WScript.Shell.
//! What IS verified on this VM: the code compiles (`cargo check` with the
//! Windows-only parts cfg-gated out, plus `cargo check --target
//! x86_64-pc-windows-msvc` if that target is installed).
//! Real behaviour must be tested on a Windows machine:
//!   1. `cargo tauri build` on Windows, install the NSIS build,
//!   2. register an .exe in PortaDesk,
//!   3. check Start menu search + the Desktop .lnk actually launch it.
//!
//! Paths used (per-user install, no admin needed):
//! - Start menu:  <Start Menu>\Programs\<name>.lnk
//! - Desktop:     <Desktop>\<name>.lnk
//!   Both are resolved with [Environment]::GetFolderPath, which follows
//!   OneDrive redirection (the visible Desktop is often OneDrive\Desktop,
//!   not %USERPROFILE%\Desktop).

use crate::registry::RegisteredApp;

/// Escape a string for embedding inside a PowerShell single-quoted string.
/// Single quotes are doubled in PowerShell.
#[cfg(target_os = "windows")]
fn ps_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

/// PowerShell script that creates one .lnk shortcut with WScript.Shell.
#[cfg(target_os = "windows")]
fn make_lnk_script(lnk_path: &str, target: &str, icon: Option<&str>, workdir: &str) -> String {
    let icon_line = match icon {
        Some(i) => format!(
            "$lnk.IconLocation = {icon};\n",
            icon = ps_quote(&format!("{i},0"))
        ),
        None => String::new(),
    };
    format!(
        "$WshShell = New-Object -ComObject WScript.Shell;\n\
         $lnk = $WshShell.CreateShortcut({lnk});\n\
         $lnk.TargetPath = {target};\n\
         $lnk.WorkingDirectory = {workdir};\n\
         {icon}\
         $lnk.Save();\n",
        lnk = ps_quote(lnk_path),
        target = ps_quote(target),
        workdir = ps_quote(workdir),
        icon = icon_line,
    )
}

/// Run a PowerShell script (hidden window, no profile). Returns stderr on failure.
#[cfg(target_os = "windows")]
fn run_powershell(script: &str) -> Result<(), String> {
    let output = std::process::Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .output()
        .map_err(|e| format!("PowerShell 실행 실패: {e}"))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(format!(
            "PowerShell 실패: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ))
    }
}

/// Run a PowerShell snippet and return its stdout, trimmed.
#[cfg(target_os = "windows")]
fn run_powershell_output(script: &str) -> Result<String, String> {
    let output = std::process::Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .output()
        .map_err(|e| format!("PowerShell 실행 실패: {e}"))?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    } else {
        Err(format!(
            "PowerShell 실패: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ))
    }
}

/// Real Desktop folder, following OneDrive redirection.
/// `%USERPROFILE%\Desktop` is wrong when OneDrive moves the Desktop folder
/// (v0.1.0 bug: the .lnk landed in C:\Users\<name>\Desktop while the visible
/// desktop was OneDrive\Desktop, so nothing showed up). GetFolderPath reads
/// the actual known-folder location. Falls back to %USERPROFILE%\Desktop.
#[cfg(target_os = "windows")]
fn resolve_desktop_dir() -> String {
    run_powershell_output("[Environment]::GetFolderPath('Desktop')")
        .ok()
        .filter(|p| !p.is_empty())
        .or_else(|| std::env::var("USERPROFILE").ok().map(|p| format!("{p}\\Desktop")))
        .unwrap_or_else(|| ".".to_string())
}

/// Real Start Menu\Programs folder (same idea as desktop_path).
#[cfg(target_os = "windows")]
fn resolve_start_menu_programs_dir() -> String {
    run_powershell_output("[Environment]::GetFolderPath('StartMenu')")
        .ok()
        .filter(|p| !p.is_empty())
        .map(|p| format!("{p}\\Programs"))
        .or_else(|| {
            std::env::var("APPDATA")
                .ok()
                .map(|a| format!("{a}\\Microsoft\\Windows\\Start Menu\\Programs"))
        })
        .unwrap_or_else(|| ".".to_string())
}

/// Create the Start menu .lnk and/or Desktop .lnk.
/// Returns (menu_entry_path, desktop_entry_path) — each None if not requested.
#[cfg(target_os = "windows")]
pub fn create_shortcuts(
    app: &RegisteredApp,
) -> Result<(Option<String>, Option<String>), String> {
    let target = std::path::Path::new(&app.exec_path);
    let workdir = target
        .parent()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();
    let icon = app.icon_path.as_deref();

    let mut menu_path = None;
    let mut desktop_path = None;

    if app.menu_register {
        let programs = resolve_start_menu_programs_dir();
        let path = format!("{programs}\\{name}.lnk", name = app.name);
        if let Some(parent) = std::path::Path::new(&path).parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        run_powershell(&make_lnk_script(&path, &app.exec_path, icon, &workdir))?;
        menu_path = Some(path);
    }

    if app.desktop_shortcut {
        // Desktop may be redirected (OneDrive); use the real known-folder path.
        let desktop = resolve_desktop_dir();
        let path = format!("{desktop}\\{name}.lnk", name = app.name);
        if let Some(parent) = std::path::Path::new(&path).parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        run_powershell(&make_lnk_script(&path, &app.exec_path, icon, &workdir))?;
        desktop_path = Some(path);
    }

    Ok((menu_path, desktop_path))
}

/// Delete the .lnk files created by `create_shortcuts`.
#[cfg(target_os = "windows")]
pub fn remove_shortcuts(app: &RegisteredApp) -> Result<(), String> {
    for p in [&app.menu_entry_path, &app.desktop_entry_path]
        .into_iter()
        .flatten()
    {
        let _ = std::fs::remove_file(p);
    }
    Ok(())
}

// Non-Windows builds: compile-safe stubs. The registry dispatches on
// cfg!(target_os), so these are never called on Linux/macOS — they only
// exist so the crate compiles everywhere. The real code above is only
// compiled on Windows (see the #[cfg(target_os = "windows")] gates).
#[cfg(not(target_os = "windows"))]
pub fn create_shortcuts(
    _app: &RegisteredApp,
) -> Result<(Option<String>, Option<String>), String> {
    Err("Windows 전용 함수야. 이 Linux VM에서는 실동작 테스트가 안 돼.".to_string())
}

#[cfg(not(target_os = "windows"))]
pub fn remove_shortcuts(_app: &RegisteredApp) -> Result<(), String> {
    Err("Windows 전용 함수야. 이 Linux VM에서는 실동작 테스트가 안 돼.".to_string())
}
