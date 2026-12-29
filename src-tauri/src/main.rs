// No console window beside the launcher in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod apps;
mod catalog;
mod games;
mod home;
mod system;
mod update;

fn main() {
    // A game's folder holds a copy of this program as its uninstaller.
    if std::env::args().nth(1).as_deref() == Some("--uninstall") {
        std::process::exit(match games::uninstall_here() {
            Ok(()) => 0,
            Err(error) => {
                eprintln!("{error}");
                1
            }
        });
    }
    tauri::Builder::default()
        .setup(|app| home::open(app))
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(tauri::generate_handler![
            catalog::catalog,
            apps::installed_version,
            apps::unfinished,
            apps::latest_release,
            apps::install,
            apps::launch,
            apps::uninstall,
            apps::can_remove_dock,
            apps::remove_dock,
            apps::open_link,
            update::check_dock_update,
            update::update_dock,
        ])
        .run(tauri::generate_context!())
        .expect("BryDock could not start");
}
