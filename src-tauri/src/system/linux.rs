//! Apps arrive as an AppImage, kept in BryGroup's folder with a menu entry.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::catalog::App;

pub const LABEL: &str = "Linux";

pub fn pick(names: &[&str]) -> Option<usize> {
    let processor = if cfg!(target_arch = "aarch64") { "aarch64" } else { "amd64" };
    names.iter().position(|name| name.ends_with(".AppImage") && name.contains(processor))
}

fn home() -> Result<PathBuf, String> {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| "The home folder is unknown".into())
}

fn share() -> Result<PathBuf, String> {
    Ok(home()?.join(".local/share"))
}

struct Places {
    folder: PathBuf,
    program: PathBuf,
    version: PathBuf,
    entry: PathBuf,
}

fn places(app: &App) -> Result<Places, String> {
    let folder = share()?.join("BryGroup/Apps").join(&app.product);
    Ok(Places {
        program: folder.join("app.AppImage"),
        version: folder.join("version"),
        entry: share()?.join("applications").join(format!("brydock-{}.desktop", app.product)),
        folder,
    })
}

pub fn installed(app: &App) -> Option<(String, PathBuf)> {
    let places = places(app).ok()?;
    let version = fs::read_to_string(&places.version).ok()?;
    places.program.is_file().then_some((version, places.folder))
}

pub fn install(app: &App, image: &Path, version: &str) -> Result<(), String> {
    let places = places(app)?;
    let written = |result: std::io::Result<()>| result.map_err(|e| format!("Could not install: {e}"));
    written(fs::create_dir_all(&places.folder))?;
    // Copied beside the old one first, as a running program cannot be overwritten.
    let partial = places.folder.join("app.partial");
    written(fs::copy(image, &partial).map(drop))?;
    written(fs::set_permissions(&partial, fs::Permissions::from_mode(0o755)))?;
    written(fs::rename(&partial, &places.program))?;
    written(fs::write(&places.version, version))?;
    let entry = format!(
        "[Desktop Entry]\nType=Application\nName={}\nExec=\"{}\"\nTerminal=false\n",
        app.product,
        places.program.display()
    );
    written(fs::create_dir_all(share()?.join("applications")))?;
    written(fs::write(&places.entry, entry))
}

pub fn start(app: &App) -> Result<(), String> {
    installed(app).ok_or("It is not installed")?;
    let places = places(app)?;
    Command::new(places.program)
        .current_dir(places.folder)
        .spawn()
        .map(drop)
        .map_err(|e| e.to_string())
}

pub fn remove(app: &App) -> Result<(), String> {
    let places = places(app)?;
    let _ = fs::remove_file(places.entry);
    fs::remove_dir_all(places.folder).map_err(|e| e.to_string())
}

pub fn data_roots() -> Vec<PathBuf> {
    let Ok(home) = home() else {
        return Vec::new();
    };
    [".local/share", ".config", ".cache"].map(|name| home.join(name)).into()
}

pub fn open(url: &str) -> Result<(), String> {
    Command::new("xdg-open").arg(url).spawn().map(drop).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_app_installs_and_is_removed() {
        let image = std::env::temp_dir().join("brydock-probe.AppImage");
        fs::write(&image, "#!/bin/sh\n").unwrap();
        let app = App { repo: String::new(), product: "BryDock Probe".into(), data: Vec::new() };

        install(&app, &image, "1.2.3").unwrap();
        assert_eq!(installed(&app).map(|found| found.0).as_deref(), Some("1.2.3"));
        remove(&app).unwrap();
        assert!(installed(&app).is_none());
        fs::remove_file(image).unwrap();
    }
}
