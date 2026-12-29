//! Apps arrive as a disk image and are copied into the user's own Applications
//! folder, which needs no password.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::catalog::App;

pub const LABEL: &str = "macOS";

/// A universal image if there is one, otherwise the one for this processor.
pub fn pick(names: &[&str]) -> Option<usize> {
    let processor = if cfg!(target_arch = "aarch64") { "aarch64" } else { "x64" };
    ["universal", processor]
        .iter()
        .find_map(|wanted| names.iter().position(|name| name.ends_with(".dmg") && name.contains(wanted)))
}

fn home() -> Result<PathBuf, String> {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| "The home folder is unknown".into())
}

fn bundle(app: &App) -> Result<PathBuf, String> {
    Ok(home()?.join("Applications").join(format!("{}.app", app.product)))
}

fn run(command: &mut Command) -> Result<String, String> {
    let output = command.output().map_err(|e| e.to_string())?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).trim().to_owned())
        .ok_or_else(|| String::from_utf8_lossy(&output.stderr).trim().to_owned())
}

/// The version the app states about itself, so one dragged to the Trash is gone.
pub fn installed(app: &App) -> Option<(String, PathBuf)> {
    let bundle = bundle(app).ok()?;
    let version = run(Command::new("/usr/libexec/PlistBuddy")
        .args(["-c", "Print :CFBundleShortVersionString"])
        .arg(bundle.join("Contents/Info.plist")))
    .ok()?;
    Some((version, bundle))
}

pub fn install(app: &App, image: &Path, _: &str) -> Result<(), String> {
    let mount = std::env::temp_dir().join("brydock").join("mount");
    fs::create_dir_all(&mount).map_err(|e| e.to_string())?;
    run(Command::new("hdiutil")
        .args(["attach", "-nobrowse", "-readonly", "-mountpoint"])
        .arg(&mount)
        .arg(image))
    .map_err(|e| format!("The disk image did not open: {e}"))?;
    let result = copy(app, &mount);
    let _ = run(Command::new("hdiutil").args(["detach", "-force"]).arg(&mount));
    result
}

fn copy(app: &App, mount: &Path) -> Result<(), String> {
    let source = fs::read_dir(mount)
        .map_err(|e| e.to_string())?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .find(|path| path.extension().is_some_and(|extension| extension == "app"))
        .ok_or("The disk image holds no app")?;
    let target = bundle(app)?;
    let partial = target.with_extension("partial");
    let _ = fs::remove_dir_all(&partial);
    fs::create_dir_all(home()?.join("Applications")).map_err(|e| e.to_string())?;
    // ditto keeps the bundle's links and signature intact.
    run(Command::new("ditto").arg(&source).arg(&partial))
        .map_err(|e| format!("The app could not be copied: {e}"))?;
    if target.exists() {
        fs::remove_dir_all(&target).map_err(|e| e.to_string())?;
    }
    fs::rename(&partial, &target).map_err(|e| e.to_string())
}

pub fn start(app: &App) -> Result<(), String> {
    let (_, bundle) = installed(app).ok_or("It is not installed")?;
    Command::new("open").arg(bundle).spawn().map(drop).map_err(|e| e.to_string())
}

pub fn remove(app: &App) -> Result<(), String> {
    let (_, bundle) = installed(app).ok_or("It is not installed")?;
    fs::remove_dir_all(bundle).map_err(|e| e.to_string())
}

pub fn data_roots() -> Vec<PathBuf> {
    let Ok(library) = home().map(|home| home.join("Library")) else {
        return Vec::new();
    };
    ["Application Support", "Caches", "WebKit", "Logs"].map(|name| library.join(name)).into()
}

pub fn open(url: &str) -> Result<(), String> {
    Command::new("open").arg(url).spawn().map(drop).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Makes a small disk image and takes it through install and removal.
    #[test]
    fn an_app_installs_from_its_image_and_is_removed() {
        let work = std::env::temp_dir().join("brydock-test");
        let _ = fs::remove_dir_all(&work);
        let contents = work.join("source/Probe.app/Contents");
        fs::create_dir_all(&contents).unwrap();
        let plist = r#"<?xml version="1.0"?><plist version="1.0"><dict>
            <key>CFBundleShortVersionString</key><string>1.2.3</string></dict></plist>"#;
        fs::write(contents.join("Info.plist"), plist).unwrap();
        let image = work.join("probe.dmg");
        run(Command::new("hdiutil")
            .args(["create", "-quiet", "-volname", "Probe", "-srcfolder"])
            .arg(work.join("source"))
            .arg(&image))
        .unwrap();
        let app = App { repo: String::new(), product: "BryDock Probe".into(), data: Vec::new() };

        install(&app, &image, "1.2.3").unwrap();
        assert_eq!(installed(&app).map(|found| found.0).as_deref(), Some("1.2.3"));
        remove(&app).unwrap();
        assert!(installed(&app).is_none());
        fs::remove_dir_all(work).unwrap();
    }
}
