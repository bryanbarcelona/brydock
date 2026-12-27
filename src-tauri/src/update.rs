//! BryDock updating itself from the download site.
//!
//! The release is signed with the project's own update key, so a file that was
//! swapped on the way, or on the server, is refused.

use std::time::Duration;

use tauri::AppHandle;
use tauri::ipc::Channel;
use tauri_plugin_updater::{Update, UpdaterExt};

async fn newer(handle: &AppHandle) -> Result<Option<Update>, String> {
    handle
        .updater_builder()
        .timeout(Duration::from_secs(60))
        .build()
        .map_err(|e| e.to_string())?
        .check()
        .await
        .map_err(|e| e.to_string())
}

/// The version on offer, if it is newer than this one.
#[tauri::command]
pub async fn check_dock_update(handle: AppHandle) -> Result<Option<String>, String> {
    Ok(newer(&handle).await?.map(|update| update.version))
}

/// Downloads and installs the newer version. On Windows the installer closes
/// BryDock and starts it again.
#[tauri::command]
pub async fn update_dock(handle: AppHandle, progress: Channel<u64>) -> Result<(), String> {
    let update = newer(&handle).await?.ok_or("BryDock is up to date")?;
    let mut received = 0;
    update
        .download_and_install(
            move |chunk, total| {
                received += chunk as u64;
                if let Some(total) = total.filter(|total| *total > 0) {
                    let _ = progress.send(received * 100 / total);
                }
            },
            || {},
        )
        .await
        .map_err(|e| e.to_string())
}
