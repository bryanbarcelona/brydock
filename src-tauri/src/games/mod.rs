//! Games too large for an installer, listed file by file in a manifest.
//!
//! Reading the manifest works everywhere, so the store can show a game's size on
//! any system. Installing is written for Windows, where the games run.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::apps::http;
use crate::catalog::Game;

#[cfg(windows)]
mod install;
#[cfg(windows)]
pub use install::{install, installed, launch, unfinished, uninstall, uninstall_here};

#[cfg(not(windows))]
mod unsupported;
#[cfg(not(windows))]
pub use unsupported::{install, installed, launch, unfinished, uninstall, uninstall_here};

const LARGEST_PIECE: u64 = 8 << 20;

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
}
