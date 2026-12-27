//! Where BryDock keeps its own data, and the window that uses it.
//!
//! Everything sits in `BryGroup\BryDock` under local app data. Removing BryDock
//! removes that folder; see `hooks.nsh`.

use std::fs;
use std::path::PathBuf;

use tauri::{App, AppHandle, Manager, WebviewWindowBuilder};

/// Where versions up to 0.1.0 kept their data.
const FORMER: &str = "io.github.bryanbarcelona.brydock";

pub fn folder(handle: &AppHandle) -> Result<PathBuf, String> {
    let local = handle.path().local_data_dir().map_err(|e| e.to_string())?;
    Ok(local.join("BryGroup").join("BryDock"))
}

pub fn open(app: &App) -> Result<(), Box<dyn std::error::Error>> {
    let handle = app.handle();
    for root in [handle.path().local_data_dir()?, handle.path().data_dir()?] {
        // Nothing uses it any more; a folder that stays is tried again next time.
        let _ = fs::remove_dir_all(root.join(FORMER));
    }
    let window = app.config().app.windows.first().ok_or("No window is configured")?;
    WebviewWindowBuilder::from_config(handle, window)?
        .data_directory(folder(handle)?)
        .build()?;
    Ok(())
}
