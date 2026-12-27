//! Installs games too large for an installer, piece by piece.
//!
//! A game's manifest lists each file as a row of pieces named by their checksum.
//! Only pieces that are not already on this PC are downloaded, so an update
//! fetches what changed. The new version is built beside the old one and swapped
//! in at the end, and an interrupted download picks up where it stopped.
//!
//! Uninstalling takes everything: the game, its shortcuts, its entry under
//! Windows' Apps and its data folder, unless saves are to be kept.

use std::collections::{HashMap, HashSet};
use std::fs::{self, File, OpenOptions};
use std::io::Read;
use std::os::windows::fs::FileExt;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread;
use std::time::Duration;

use flate2::read::ZlibDecoder;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, IPersistFile,
};
use windows::Win32::UI::Shell::{
    FOLDERID_Desktop, FOLDERID_Programs, IShellLinkW, KF_FLAG_DEFAULT, SHGetKnownFolderPath, ShellLink,
};
use windows::core::{GUID, HSTRING, Interface};
use winreg::RegKey;
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};

use crate::apps::{Progress, http};
use crate::catalog::Game;

const UNINSTALL: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";
const RECORD: &str = "brydock-game.json";
const WORKERS: usize = 6;
const ATTEMPTS: u32 = 4;
const LARGEST_PIECE: u64 = 8 << 20;
/// Left free beyond what the game needs.
const SPARE: u64 = 500 << 20;
const NO_WINDOW: u32 = 0x0800_0000;

type Report<'a> = &'a (dyn Fn(Progress) + Sync);

/// A piece: its checksum, its length and its length as downloaded.
#[derive(Clone, Serialize, Deserialize)]
pub struct Piece(String, u64, u64);

#[derive(Clone, Serialize, Deserialize)]
struct Entry {
    path: String,
    size: u64,
    chunks: Vec<Piece>,
}

#[derive(Serialize, Deserialize)]
pub struct Manifest {
    pub version: String,
    launch: String,
    runtime: Option<String>,
    files: Vec<Entry>,
}

impl Manifest {
    /// The bytes a fresh install downloads; a piece used twice is fetched once.
    pub fn download_size(&self) -> u64 {
        let pieces: HashMap<&str, u64> = self
            .files
            .iter()
            .flat_map(|entry| &entry.chunks)
            .map(|Piece(name, _, packed)| (name.as_str(), *packed))
            .collect();
        pieces.values().sum()
    }

    pub fn installed_size(&self) -> u64 {
        self.files.iter().map(|entry| entry.size).sum()
    }
}

/// Kept in the game's folder, so that it can be updated and removed without the
/// catalogue.
#[derive(Serialize, Deserialize)]
struct Record {
    product: String,
    data: Vec<String>,
    saves: Vec<String>,
    shortcuts: Vec<PathBuf>,
    manifest: Manifest,
}

fn local() -> Result<PathBuf, String> {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .ok_or_else(|| "Windows did not say where local app data is".into())
}

struct Places {
    folder: PathBuf,
    partial: PathBuf,
    old: PathBuf,
}

fn places(product: &str) -> Result<Places, String> {
    let programs = local()?.join("Programs");
    Ok(Places {
        folder: programs.join(product),
        partial: programs.join(format!("{product}.partial")),
        old: programs.join(format!("{product}.old")),
    })
}

fn record(folder: &Path) -> Option<Record> {
    serde_json::from_slice(&fs::read(folder.join(RECORD)).ok()?).ok()
}

/// A path from a manifest, refused unless it stays inside the game's folder.
fn inside(folder: &Path, path: &str) -> Result<PathBuf, String> {
    let safe = !path.is_empty()
        && path.split('/').all(|part| {
            !part.is_empty() && !part.ends_with(['.', ' ']) && !part.contains(['\\', ':', '*', '?', '"', '<', '>', '|'])
        });
    safe.then(|| folder.join(path))
        .ok_or_else(|| format!("The game lists an unsafe file: {path}"))
}

fn check(manifest: &Manifest) -> Result<(), String> {
    let folder = Path::new("");
    for entry in &manifest.files {
        inside(folder, &entry.path)?;
        let sound = entry.chunks.iter().all(|Piece(name, length, _)| {
            name.len() == 64 && name.bytes().all(|b| b.is_ascii_hexdigit()) && *length <= LARGEST_PIECE
        });
        if !sound || entry.chunks.iter().map(|piece| piece.1).sum::<u64>() != entry.size {
            return Err(format!("The game's file list is damaged at {}", entry.path));
        }
    }
    inside(folder, &manifest.launch)?;
    if let Some(runtime) = &manifest.runtime {
        inside(folder, runtime)?;
    }
    Ok(())
}

pub fn latest(game: &Game) -> Result<Manifest, String> {
    let manifest: Manifest = http()
        .get(&game.manifest)
        .header("Cache-Control", "no-cache")
        .call()
        .and_then(|mut response| response.body_mut().with_config().limit(64 << 20).read_json())
        .map_err(|e| format!("Could not reach the game server: {e}"))?;
    check(&manifest)?;
    Ok(manifest)
}

/// The installed version and folder, read from the entry Windows lists under Apps.
pub fn installed(product: &str) -> Option<(String, PathBuf)> {
    let key = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(format!(r"{UNINSTALL}\{product}"))
        .ok()?;
    let version: String = key.get_value("DisplayVersion").ok()?;
    let folder = places(product).ok()?.folder;
    let launch = record(&folder)?.manifest.launch;
    folder.join(launch).is_file().then_some((version, folder))
}

/// Whether a download was left unfinished.
pub fn unfinished(product: &str) -> bool {
    places(product).is_ok_and(|places| places.partial.is_dir())
}

/// A running program cannot be opened for writing.
fn running(record: &Record, folder: &Path) -> bool {
    record
        .manifest
        .files
        .iter()
        .filter(|entry| entry.path.to_ascii_lowercase().ends_with(".exe"))
        .map(|entry| folder.join(&entry.path))
        .any(|program| program.is_file() && OpenOptions::new().append(true).open(program).is_err())
}

fn checksum(data: &[u8]) -> String {
    Sha256::digest(data).iter().map(|b| format!("{b:02x}")).collect()
}

/// The piece at `offset`, if the file holds it.
fn held(file: &File, offset: u64, piece: &Piece) -> Option<Vec<u8>> {
    let mut data = vec![0; usize::try_from(piece.1).ok()?];
    let mut read = 0;
    while read < data.len() {
        match file.seek_read(&mut data[read..], offset + read as u64) {
            Ok(0) | Err(_) => return None,
            Ok(count) => read += count,
        }
    }
    (checksum(&data) == piece.0).then_some(data)
}

fn write(path: &Path, offset: u64, data: &[u8]) -> Result<(), String> {
    let file = OpenOptions::new().write(true).open(path).map_err(|e| e.to_string())?;
    let mut written = 0;
    while written < data.len() {
        written += file
            .seek_write(&data[written..], offset + written as u64)
            .map_err(|e| format!("Could not write the game: {e}"))?;
    }
    Ok(())
}

fn free_space(folder: &Path) -> Result<u64, String> {
    let mut free = 0;
    unsafe { GetDiskFreeSpaceExW(&HSTRING::from(folder), Some(&mut free), None, None) }
        .map_err(|e| e.to_string())?;
    Ok(free)
}

/// Pieces still to download, each with every place it belongs.
type Wanted = HashMap<String, (Piece, Vec<(PathBuf, u64)>)>;

/// Lays out the new version's files, fills in what is already on this PC and
/// lists the rest.
fn prepare(manifest: &Manifest, places: &Places, report: Report) -> Result<Wanted, String> {
    let previous = record(&places.folder);
    let mut known: HashMap<&str, (PathBuf, u64)> = HashMap::new();
    if let Some(previous) = &previous {
        for entry in &previous.manifest.files {
            let mut offset = 0;
            for piece in &entry.chunks {
                known.insert(&piece.0, (places.folder.join(&entry.path), offset));
                offset += piece.1;
            }
        }
    }

    let total: u64 = manifest.files.iter().map(|entry| entry.size).sum();
    let laid_out: u64 = manifest
        .files
        .iter()
        .filter_map(|entry| fs::metadata(places.partial.join(&entry.path)).ok())
        .map(|file| file.len())
        .sum();
    let needed = total.saturating_sub(laid_out) + SPARE;
    fs::create_dir_all(&places.partial).map_err(|e| e.to_string())?;
    let free = free_space(&places.partial)?;
    if free < needed {
        let gb = |bytes: u64| bytes.div_ceil(100_000_000) as f64 / 10.0;
        return Err(format!("Not enough disk space: {} GB needed, {} GB free", gb(needed), gb(free)));
    }

    let mut wanted = Wanted::new();
    let mut checked = 0;
    for entry in &manifest.files {
        let path = inside(&places.partial, &entry.path)?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        // A file left by an interrupted attempt may already hold pieces.
        let resumed = path.is_file();
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&path)
            .map_err(|e| e.to_string())?;
        file.set_len(entry.size).map_err(|e| format!("Could not write the game: {e}"))?;
        let mut offset = 0;
        for piece in &entry.chunks {
            if !(resumed && held(&file, offset, piece).is_some()) {
                let copied = known.get(piece.0.as_str()).and_then(|(source, at)| {
                    held(&File::open(source).ok()?, *at, piece)
                });
                match copied {
                    Some(data) => write(&path, offset, &data)?,
                    None => wanted
                        .entry(piece.0.clone())
                        .or_insert_with(|| (piece.clone(), Vec::new()))
                        .1
                        .push((path.clone(), offset)),
                }
            }
            offset += piece.1;
            checked += piece.1;
            if previous.is_some() || resumed {
                report(Progress::Checking { done: checked, total });
            }
        }
    }
    Ok(wanted)
}

fn fetch(agent: &ureq::Agent, address: &str, piece: &Piece) -> Result<Vec<u8>, String> {
    let mut response = agent.get(address).call().map_err(|e| e.to_string())?;
    let mut data = Vec::new();
    ZlibDecoder::new(response.body_mut().as_reader())
        .take(piece.1 + 1)
        .read_to_end(&mut data)
        .map_err(|e| e.to_string())?;
    if data.len() as u64 != piece.1 || checksum(&data) != piece.0 {
        return Err("a piece arrived damaged".into());
    }
    Ok(data)
}

fn download(game: &Game, wanted: Wanted, report: Report) -> Result<(), String> {
    let base = game.manifest.trim_end_matches("manifest.json");
    let total: u64 = wanted.values().map(|(piece, _)| piece.2).sum();
    let queue = Mutex::new(wanted.into_values().collect::<Vec<_>>());
    let received = AtomicU64::new(0);
    let stopped = AtomicBool::new(false);
    let agent = http();
    let worker = || -> Result<(), String> {
        while !stopped.load(Ordering::Relaxed) {
            let Some((piece, places)) = queue.lock().map_err(|e| e.to_string())?.pop() else {
                return Ok(());
            };
            let address = format!("{base}chunks/{}", piece.0);
            let mut attempt = 1;
            let data = loop {
                match fetch(&agent, &address, &piece) {
                    Ok(data) => break data,
                    Err(error) if attempt == ATTEMPTS => {
                        stopped.store(true, Ordering::Relaxed);
                        return Err(format!("Download stopped, press again to resume: {error}"));
                    }
                    Err(_) => thread::sleep(Duration::from_secs(u64::from(attempt) * 2)),
                }
                attempt += 1;
            };
            for (path, offset) in places {
                write(&path, offset, &data).inspect_err(|_| stopped.store(true, Ordering::Relaxed))?;
            }
            let done = received.fetch_add(piece.2, Ordering::Relaxed) + piece.2;
            report(Progress::Downloading { received: done, total });
        }
        Ok(())
    };
    thread::scope(|scope| {
        let workers: Vec<_> = (0..WORKERS).map(|_| scope.spawn(worker)).collect();
        workers
            .into_iter()
            .try_for_each(|handle| handle.join().map_err(|_| "The download stopped".to_owned())?)
    })
}

/// Removes files that an earlier, abandoned version left in the unfinished folder.
fn prune(folder: &Path, keep: &dyn Fn(&Path) -> bool) -> std::io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let path = entry?.path();
        if path.is_dir() {
            prune(&path, keep)?;
            // Fails, as it should, while the folder still holds something.
            let _ = fs::remove_dir(&path);
        } else if !keep(&path) {
            fs::remove_file(&path)?;
        }
    }
    Ok(())
}

/// The Visual C++ runtime games are built against. Its installer asks Windows for
/// permission itself, and it is shared between games, so it is never removed.
fn ensure_runtime(installer: &Path) -> Result<(), String> {
    let present = RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey(r"SOFTWARE\Microsoft\VisualStudio\14.0\VC\Runtimes\x64")
        .and_then(|key| key.get_value::<u32, _>("Installed"))
        .is_ok_and(|installed| installed == 1);
    if present {
        return Ok(());
    }
    let exit = Command::new(installer)
        .args(["/install", "/quiet", "/norestart"])
        .status()
        .map_err(|e| format!("The Visual C++ runtime did not install: {e}"))?;
    // 1638: a newer one is there. 3010: in place after the next restart.
    matches!(exit.code(), Some(0 | 1638 | 3010))
        .then_some(())
        .ok_or_else(|| format!("The Visual C++ runtime did not install ({exit})"))
}

fn known_folder(id: &GUID) -> Result<PathBuf, String> {
    unsafe {
        let path = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).map_err(|e| e.to_string())?;
        let text = path.to_string().map_err(|e| e.to_string());
        windows::Win32::System::Com::CoTaskMemFree(Some(path.0.cast()));
        text.map(PathBuf::from)
    }
}

fn shortcut(link: &Path, target: &Path, folder: &Path) -> windows::core::Result<()> {
    unsafe {
        // Fails harmlessly when this thread has already been set up.
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let shell: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        shell.SetPath(&HSTRING::from(target))?;
        shell.SetWorkingDirectory(&HSTRING::from(folder))?;
        shell.cast::<IPersistFile>()?.Save(&HSTRING::from(link), true)
    }
}

fn register(product: &str, folder: &Path, manifest: &Manifest) -> std::io::Result<()> {
    let (key, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(format!(r"{UNINSTALL}\{product}"))?;
    let uninstaller = format!("\"{}\" --uninstall", folder.join("uninstall.exe").display());
    let size: u64 = manifest.files.iter().map(|entry| entry.size).sum();
    key.set_value("DisplayName", &product)?;
    key.set_value("DisplayVersion", &manifest.version)?;
    key.set_value("DisplayIcon", &folder.join(&manifest.launch).display().to_string())?;
    key.set_value("InstallLocation", &folder.display().to_string())?;
    key.set_value("Publisher", &"BryGroup")?;
    key.set_value("UninstallString", &uninstaller)?;
    key.set_value("QuietUninstallString", &uninstaller)?;
    key.set_value("EstimatedSize", &u32::try_from(size / 1024).unwrap_or(u32::MAX))?;
    key.set_value("NoModify", &1u32)?;
    key.set_value("NoRepair", &1u32)
}

/// Installs or updates the game and returns the installed version.
pub fn install(game: &Game, report: Report) -> Result<String, String> {
    let manifest = latest(game)?;
    let places = places(&game.product)?;
    let previous = record(&places.folder);
    if places.folder.exists() && previous.is_none() {
        return Err(format!("{} already holds something else", places.folder.display()));
    }
    if previous.as_ref().is_some_and(|record| running(record, &places.folder)) {
        return Err("Close the game first".into());
    }

    let wanted = prepare(&manifest, &places, report)?;
    download(game, wanted, report)?;
    report(Progress::Installing);

    let files: HashSet<PathBuf> = manifest.files.iter().map(|entry| places.partial.join(&entry.path)).collect();
    prune(&places.partial, &|path| files.contains(path)).map_err(|e| e.to_string())?;

    // The game's own uninstaller is this program, so Windows can remove the game
    // even after BryDock is gone.
    let launcher = std::env::current_exe().map_err(|e| e.to_string())?;
    fs::copy(&launcher, places.partial.join("uninstall.exe")).map_err(|e| e.to_string())?;
    let loader = launcher.with_file_name("WebView2Loader.dll");
    if loader.is_file() {
        fs::copy(&loader, places.partial.join("WebView2Loader.dll")).map_err(|e| e.to_string())?;
    }
    if let Some(runtime) = &manifest.runtime {
        ensure_runtime(&places.partial.join(runtime))?;
    }

    // Shortcuts are made once: one the player deleted stays deleted.
    let shortcuts = match &previous {
        Some(record) => record.shortcuts.clone(),
        None => [&FOLDERID_Desktop, &FOLDERID_Programs]
            .into_iter()
            .map(|id| known_folder(id).map(|folder| folder.join(format!("{}.lnk", game.product))))
            .collect::<Result<_, _>>()?,
    };
    let kept = Record {
        product: game.product.clone(),
        data: game.data.clone(),
        saves: game.saves.clone(),
        shortcuts,
        manifest,
    };
    let text = serde_json::to_vec(&kept).map_err(|e| e.to_string())?;
    fs::write(places.partial.join(RECORD), text).map_err(|e| e.to_string())?;

    let _ = fs::remove_dir_all(&places.old);
    if places.folder.exists() {
        fs::rename(&places.folder, &places.old).map_err(|_| "Close the game first".to_owned())?;
    }
    if let Err(error) = fs::rename(&places.partial, &places.folder) {
        let _ = fs::rename(&places.old, &places.folder);
        return Err(format!("Could not put the game in place: {error}"));
    }
    let _ = fs::remove_dir_all(&places.old);

    register(&game.product, &places.folder, &kept.manifest).map_err(|e| e.to_string())?;
    if previous.is_none() {
        for link in &kept.shortcuts {
            shortcut(link, &places.folder.join(&kept.manifest.launch), &places.folder)
                .map_err(|e| format!("The game is installed, but a shortcut failed: {e}"))?;
        }
    }
    Ok(kept.manifest.version)
}

pub fn launch(product: &str) -> Result<(), String> {
    let (_, folder) = installed(product).ok_or("It is not installed")?;
    let record = record(&folder).ok_or("It is not installed")?;
    Command::new(folder.join(&record.manifest.launch))
        .current_dir(&folder)
        .spawn()
        .map(drop)
        .map_err(|e| e.to_string())
}

/// Whether a file name fits a pattern with at most one `*`.
fn fits(pattern: &str, path: &str) -> bool {
    let (pattern, path) = (pattern.to_ascii_lowercase(), path.to_ascii_lowercase());
    match pattern.split_once('*') {
        None => pattern == path,
        Some((start, end)) => {
            path.len() >= start.len() + end.len()
                && path.starts_with(start)
                && path.ends_with(end)
                && !path[start.len()..path.len() - end.len()].contains('/')
        }
    }
}

fn delete(folder: &Path) -> Result<(), String> {
    match fs::remove_dir_all(folder) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
            Err(format!("Could not remove {}: {error}", folder.display()))
        }
        _ => Ok(()),
    }
}

/// Removes a game's data folders, keeping only its saves if asked to.
fn delete_data(data: &[String], saves: &[String], keep_saves: bool) -> Result<(), String> {
    for name in data {
        let folder = local()?.join(name);
        if !keep_saves || saves.is_empty() {
            delete(&folder)?;
        } else if folder.is_dir() {
            prune(&folder, &|path| {
                let relative = path.strip_prefix(&folder).map(|p| p.to_string_lossy().replace('\\', "/"));
                relative.is_ok_and(|relative| saves.iter().any(|pattern| fits(pattern, &relative)))
            })
            .map_err(|e| e.to_string())?;
            let _ = fs::remove_dir(&folder);
        }
    }
    Ok(())
}

/// Removes the game, or what an unfinished download of it left behind.
pub fn uninstall(product: &str, keep_saves: bool) -> Result<(), String> {
    let places = places(product)?;
    let Some(record) = record(&places.folder) else {
        return delete(&places.partial);
    };
    if running(&record, &places.folder) {
        return Err("Close the game first".into());
    }
    delete_data(&record.data, &record.saves, keep_saves)?;
    for link in &record.shortcuts {
        let _ = fs::remove_file(link);
    }
    delete(&places.partial)?;
    delete(&places.old)?;

    let own = std::env::current_exe().is_ok_and(|program| program.starts_with(&places.folder));
    if own {
        // This program is inside the folder, so Windows removes it once it has closed.
        let command = format!(
            "/c ping -n 3 127.0.0.1 >nul & rmdir /s /q \"{}\"",
            places.folder.display()
        );
        Command::new("cmd")
            .raw_arg(command)
            .current_dir(std::env::temp_dir())
            .creation_flags(NO_WINDOW)
            .spawn()
            .map_err(|e| e.to_string())?;
    } else {
        delete(&places.folder)?;
    }
    RegKey::predef(HKEY_CURRENT_USER)
        .delete_subkey_all(format!(r"{UNINSTALL}\{}", record.product))
        .map_err(|e| e.to_string())
}

/// Windows' own Uninstall button runs the copy inside the game's folder.
pub fn uninstall_here() -> Result<(), String> {
    let program = std::env::current_exe().map_err(|e| e.to_string())?;
    let folder = program.parent().ok_or("No folder")?;
    let record = record(folder).ok_or("This is not a game folder")?;
    if places(&record.product)?.folder != folder {
        return Err("This is not where the game was installed".into());
    }
    uninstall(&record.product, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unsafe_paths_are_refused() {
        for path in ["../a", "a/../b", "C:/a", "/a", "a\\b", "a//b", "a."] {
            assert!(inside(Path::new("game"), path).is_err(), "{path}");
        }
        assert!(inside(Path::new("game"), "Content/Paks/a.ucas").is_ok());
    }

    #[test]
    fn save_patterns_match_one_folder_level() {
        assert!(fits("Saved/SaveGames/Slot*.sav", "saved/savegames/slot1.sav"));
        assert!(!fits("Saved/SaveGames/Slot*.sav", "Saved/SaveGames/Options.sav"));
        assert!(!fits("Saved/*.sav", "Saved/SaveGames/a.sav"));
    }
}
