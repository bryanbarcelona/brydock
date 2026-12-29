//! Apps install through their own NSIS setup and are listed under Windows' Apps.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::Duration;

use winreg::RegKey;
use winreg::enums::HKEY_CURRENT_USER;

use crate::catalog::App;

pub const LABEL: &str = "Windows";

pub fn pick(names: &[&str]) -> Option<usize> {
    names.iter().position(|name| name.ends_with("_x64-setup.exe"))
}

/// The installed version and folder, read from the entry Windows lists under Apps.
pub fn installed(app: &App) -> Option<(String, PathBuf)> {
    let key = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(format!(
            r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{}",
            app.product
        ))
        .ok()?;
    let version: String = key.get_value("DisplayVersion").ok()?;
    let folder: String = key.get_value("InstallLocation").ok()?;
    let folder = PathBuf::from(folder.trim_matches('"'));
    executable(app, &folder).is_file().then_some((version, folder))
}

fn executable(app: &App, folder: &Path) -> PathBuf {
    folder.join(format!("{}.exe", app.product))
}

pub fn install(_: &App, setup: &Path, _: &str) -> Result<(), String> {
    // /S runs the NSIS installer without any of its own windows.
    let exit = Command::new(setup)
        .arg("/S")
        .status()
        .map_err(|e| format!("The installer did not start: {e}"))?;
    exit.success()
        .then_some(())
        .ok_or_else(|| format!("The installer failed ({exit})"))
}

pub fn start(app: &App) -> Result<(), String> {
    let (_, folder) = installed(app).ok_or("It is not installed")?;
    Command::new(executable(app, &folder))
        .current_dir(&folder)
        .spawn()
        .map(drop)
        .map_err(|e| e.to_string())
}

pub fn remove(app: &App) -> Result<(), String> {
    let (_, folder) = installed(app).ok_or("It is not installed")?;
    Command::new(folder.join("uninstall.exe"))
        .arg("/S")
        .status()
        .map_err(|e| format!("The uninstaller did not start: {e}"))?;
    // NSIS hands over to a copy of itself and returns before it has finished.
    for _ in 0..120 {
        if installed(app).is_none() {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(500));
    }
    Err("The app is still installed".into())
}

pub fn data_roots() -> Vec<PathBuf> {
    ["LOCALAPPDATA", "APPDATA"]
        .into_iter()
        .filter_map(std::env::var_os)
        .map(PathBuf::from)
        .collect()
}

pub fn open(url: &str) -> Result<(), String> {
    Command::new("explorer")
        .arg(url)
        .spawn()
        .map(drop)
        .map_err(|e| e.to_string())
}
