//! Installs and starts the apps listed in the catalogue.
//!
//! The interface only ever names a title. Which repository that means comes from
//! the catalogue, so nothing running in the window can point an install elsewhere.

use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tauri::AppHandle;
use tauri::async_runtime::spawn_blocking;
use tauri::ipc::Channel;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
use winreg::enums::HKEY_CURRENT_USER;
use winreg::RegKey;

use crate::catalog::{self, App, Game};
use crate::games;

const SETUP_SUFFIX: &str = "_x64-setup.exe";

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    size: u64,
    digest: Option<String>,
    browser_download_url: String,
}

#[derive(Clone, Serialize)]
#[serde(tag = "step", rename_all = "lowercase")]
pub enum Progress {
    Checking { done: u64, total: u64 },
    Downloading { received: u64, total: u64 },
    Installing,
}

/// How a title is installed: by its own installer, or piece by piece.
enum Target {
    App(App),
    Game(Game),
}

fn find(name: &str) -> Result<Target, String> {
    catalog::current()?
        .titles
        .into_iter()
        .find(|title| title.name == name)
        .and_then(|title| title.game.map(Target::Game).or(title.app.map(Target::App)))
        .ok_or_else(|| format!("{name} cannot be installed"))
}

/// The installed version and folder, read from the entry Windows lists under Apps.
fn installed(app: &App) -> Option<(String, PathBuf)> {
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

/// HTTP through Windows' own TLS and certificate store.
pub fn http() -> ureq::Agent {
    let tls = TlsConfig::builder()
        .provider(TlsProvider::NativeTls)
        .root_certs(RootCerts::PlatformVerifier)
        .build();
    ureq::Agent::config_builder()
        .tls_config(tls)
        .user_agent("BryDock")
        .build()
        .into()
}

fn latest(app: &App) -> Result<Release, String> {
    http().get(format!("https://api.github.com/repos/{}/releases/latest", app.repo))
        .call()
        .and_then(|mut response| response.body_mut().read_json())
        .map_err(|e| format!("Could not reach GitHub: {e}"))
}

fn version(release: &Release) -> String {
    release.tag_name.trim_start_matches('v').to_owned()
}

/// Saves the setup file and checks it against the checksum GitHub publishes.
fn download(asset: &Asset, target: &Path, mut report: impl FnMut(u64)) -> Result<(), String> {
    let expected = asset
        .digest
        .as_deref()
        .and_then(|digest| digest.strip_prefix("sha256:"))
        .ok_or("The release has no checksum, so it was not downloaded")?;
    let mut response = http().get(&asset.browser_download_url)
        .call()
        .map_err(|e| format!("Download failed: {e}"))?;
    let mut reader = response.body_mut().as_reader();
    let mut file = File::create(target).map_err(|e| e.to_string())?;
    let mut hash = Sha256::new();
    let mut buffer = vec![0; 64 * 1024];
    let mut received = 0;
    let mut reported = 0;
    loop {
        let count = reader
            .read(&mut buffer)
            .map_err(|e| format!("Download failed: {e}"))?;
        if count == 0 {
            break;
        }
        file.write_all(&buffer[..count]).map_err(|e| e.to_string())?;
        hash.update(&buffer[..count]);
        received += count as u64;
        if received - reported >= 512 * 1024 || received == asset.size {
            reported = received;
            report(received);
        }
    }
    let actual: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    if actual != expected {
        return Err("The download is damaged. Try again.".into());
    }
    Ok(())
}

fn run_install(name: &str, progress: &Channel<Progress>) -> Result<String, String> {
    let app = match find(name)? {
        Target::App(app) => app,
        Target::Game(game) => {
            return games::install(&game, &|step| {
                let _ = progress.send(step);
            });
        }
    };
    let release = latest(&app)?;
    let asset = release
        .assets
        .iter()
        .find(|asset| asset.name.ends_with(SETUP_SUFFIX))
        .ok_or("The latest release has no Windows installer")?;
    let file_name = Path::new(&asset.name)
        .file_name()
        .ok_or("The installer has no usable name")?;
    let folder = std::env::temp_dir().join("brydock");
    fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let setup = folder.join(file_name);

    let result = download(asset, &setup, |received| {
        let _ = progress.send(Progress::Downloading { received, total: asset.size });
    })
    .and_then(|()| {
        let _ = progress.send(Progress::Installing);
        // /S runs the NSIS installer without any of its own windows.
        let exit = Command::new(&setup)
            .arg("/S")
            .status()
            .map_err(|e| format!("The installer did not start: {e}"))?;
        exit.success()
            .then(|| version(&release))
            .ok_or_else(|| format!("The installer failed ({exit})"))
    });
    let _ = fs::remove_file(&setup);
    result
}

/// The installed version, read locally so it is cheap enough to poll.
#[tauri::command]
pub fn installed_version(name: String) -> Result<Option<String>, String> {
    let found = match find(&name)? {
        Target::App(app) => installed(&app),
        Target::Game(game) => games::installed(&game.product),
    };
    Ok(found.map(|(version, _)| version))
}

/// Whether a game's download was left unfinished, to be resumed or discarded.
#[tauri::command]
pub fn unfinished(name: String) -> Result<bool, String> {
    Ok(match find(&name)? {
        Target::App(_) => false,
        Target::Game(game) => games::unfinished(&game.product),
    })
}

/// The newest version, how much a fresh install of it downloads and, where that
/// is known beforehand, the space it then takes.
#[derive(Serialize)]
pub struct Newest {
    version: String,
    size: Option<u64>,
    disk: Option<u64>,
}

#[tauri::command]
pub async fn latest_release(name: String) -> Result<Newest, String> {
    spawn_blocking(move || match find(&name)? {
        Target::App(app) => {
            let release = latest(&app)?;
            let setup = release.assets.iter().find(|asset| asset.name.ends_with(SETUP_SUFFIX));
            Ok(Newest { version: version(&release), size: setup.map(|asset| asset.size), disk: None })
        }
        Target::Game(game) => {
            let manifest = games::latest(&game)?;
            let (size, disk) = (Some(manifest.download_size()), Some(manifest.installed_size()));
            Ok(Newest { version: manifest.version, size, disk })
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Removes an app the way Windows would, without its windows, and then its data.
fn remove_app(app: &App, keep_data: bool) -> Result<(), String> {
    let (_, folder) = installed(app).ok_or("It is not installed")?;
    Command::new(folder.join("uninstall.exe"))
        .arg("/S")
        .status()
        .map_err(|e| format!("The uninstaller did not start: {e}"))?;
    // NSIS hands over to a copy of itself and returns before it has finished.
    for _ in 0..120 {
        if installed(app).is_none() {
            if !keep_data {
                for root in ["LOCALAPPDATA", "APPDATA"] {
                    for name in &app.data {
                        let Some(root) = std::env::var_os(root) else { continue };
                        match fs::remove_dir_all(Path::new(&root).join(name)) {
                            Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                                return Err(format!("Some data could not be removed: {error}"));
                            }
                            _ => {}
                        }
                    }
                }
            }
            return Ok(());
        }
        thread::sleep(Duration::from_millis(500));
    }
    Err("The app is still installed".into())
}

/// Removes a title and everything it left, unless saves or settings are to stay.
#[tauri::command]
pub async fn uninstall(name: String, keep: bool) -> Result<(), String> {
    spawn_blocking(move || match find(&name)? {
        Target::App(app) => remove_app(&app, keep),
        Target::Game(game) => games::uninstall(&game.product, keep),
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Opens a link from the catalogue in the default browser. Other addresses are
/// refused, for the same reason repositories are fixed.
#[tauri::command]
pub fn open_link(url: String) -> Result<(), String> {
    if !catalog::current()?
        .titles
        .iter()
        .flat_map(|title| &title.links)
        .any(|link| link.url == url)
    {
        return Err("That link is not in the catalogue".into());
    }
    Command::new("explorer")
        .arg(url)
        .spawn()
        .map(drop)
        .map_err(|e| e.to_string())
}

/// The launcher's own uninstaller, present only when it was installed.
fn own_uninstaller() -> Option<PathBuf> {
    let folder = std::env::current_exe().ok()?.parent()?.to_owned();
    let uninstaller = folder.join("uninstall.exe");
    uninstaller.is_file().then_some(uninstaller)
}

#[tauri::command]
pub fn can_remove_dock() -> bool {
    own_uninstaller().is_some()
}

/// Runs the launcher's uninstaller without its windows, and closes. The
/// interface has already asked for confirmation.
#[tauri::command]
pub fn remove_dock(handle: AppHandle) -> Result<(), String> {
    let uninstaller = own_uninstaller().ok_or("BryDock was not installed")?;
    Command::new(uninstaller).arg("/S").spawn().map_err(|e| e.to_string())?;
    handle.exit(0);
    Ok(())
}

#[tauri::command]
pub async fn install(name: String, progress: Channel<Progress>) -> Result<String, String> {
    spawn_blocking(move || run_install(&name, &progress))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn launch(name: String) -> Result<(), String> {
    let app = match find(&name)? {
        Target::App(app) => app,
        Target::Game(game) => return games::launch(&game.product),
    };
    let (_, folder) = installed(&app).ok_or("It is not installed")?;
    Command::new(executable(&app, &folder))
        .current_dir(&folder)
        .spawn()
        .map(drop)
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "downloads the real release"]
    fn downloads_the_latest_release_intact() {
        let Ok(Target::App(app)) = find("The Good Bits") else {
            panic!("not an app");
        };
        let release = latest(&app).unwrap();
        let asset = release
            .assets
            .iter()
            .find(|asset| asset.name.ends_with(SETUP_SUFFIX))
            .unwrap();
        let target = std::env::temp_dir().join("brydock-test-setup.exe");
        let mut last = 0;
        let result = download(asset, &target, |received| last = received);
        let _ = fs::remove_file(&target);
        result.unwrap();
        assert_eq!(last, asset.size);
        println!("{} {} {last} bytes", version(&release), asset.name);
    }
}
