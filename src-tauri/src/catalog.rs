//! The list of titles, fetched from the download site so that adding one does not
//! take a new BryDock.
//!
//! The site's copy wins; without a connection the last one fetched is used. What a fetched copy may ask for is limited here, because it decides which
//! installers run.

use std::fs;
use std::sync::RwLock;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::async_runtime::spawn_blocking;
use tauri::AppHandle;

/// Only releases from this account can be installed, whatever the site says.
const OWNER: &str = "bryanbarcelona/";

/// Test builds set `BRYDOCK_SITE` while compiling to use a local server.
const SITE: &str = match option_env!("BRYDOCK_SITE") {
    Some(site) => site,
    None => "https://brydock.bryanbarcelona.com",
};

/// Games are only downloaded from here. Test builds set `BRYDOCK_GAMES`.
const GAMES: &str = match option_env!("BRYDOCK_GAMES") {
    Some(address) => address,
    None => "https://downloads.bryanbarcelona.com/",
};
/// Folders in local app data that no game may claim, and so never delete.
const SHARED: [&str; 7] = ["brygroup", "brydock", "microsoft", "programs", "temp", "packages", "google"];

static CURRENT: RwLock<Option<String>> = RwLock::new(None);

#[derive(Deserialize)]
pub struct Catalog {
    pub brands: Vec<Brand>,
    pub titles: Vec<Title>,
}

#[derive(Deserialize)]
pub struct Brand {
    id: String,
}

#[derive(Deserialize)]
pub struct Title {
    pub name: String,
    brand: String,
    pub app: Option<App>,
    pub game: Option<Game>,
    #[serde(default)]
    pub links: Vec<Link>,
}

#[derive(Deserialize)]
pub struct Link {
    pub url: String,
}

#[derive(Deserialize)]
pub struct App {
    pub repo: String,
    pub product: String,
    /// The app's folders in local and roaming app data, removed with it.
    #[serde(default)]
    pub data: Vec<String>,
}

/// A game installed piece by piece, from its manifest.
#[derive(Deserialize)]
pub struct Game {
    pub manifest: String,
    pub product: String,
    /// Folders the game keeps in local app data, removed with it.
    #[serde(default)]
    pub data: Vec<String>,
    /// Save files within those folders, which the player may keep.
    #[serde(default)]
    pub saves: Vec<String>,
    #[serde(default = "windows_only")]
    pub systems: Vec<String>,
}

fn windows_only() -> Vec<String> {
    vec!["Windows".into()]
}

#[derive(Serialize)]
pub struct Store {
    json: String,
    site: &'static str,
    /// Whether it came from the site just now, and so should its pictures.
    fresh: bool,
}

fn parse(json: &str) -> Result<Catalog, String> {
    let catalog: Catalog = serde_json::from_str(json).map_err(|e| e.to_string())?;
    for title in &catalog.titles {
        if !catalog.brands.iter().any(|brand| brand.id == title.brand) {
            return Err(format!("{} belongs to no division", title.name));
        }
        if let Some(app) = &title.app {
            let own = app.repo.strip_prefix(OWNER).is_some_and(|name| !name.contains(['/', '?', '#']));
            // The product names a registry key and a program file.
            let data = app.data.iter().all(|name| plain(name) && !SHARED.contains(&name.to_ascii_lowercase().as_str()));
            if !own || !data || app.product.contains(['\\', '/', ':']) {
                return Err(format!("{} is not an app BryDock may install", title.name));
            }
        }
        if title.game.as_ref().is_some_and(|game| !allowed(game)) {
            return Err(format!("{} is not a game BryDock may install", title.name));
        }
        if title.links.iter().any(|link| !link.url.starts_with("https://")) {
            return Err(format!("{} has a link that is not https", title.name));
        }
    }
    Ok(catalog)
}

/// One folder name: nothing that could reach outside its parent.
fn plain(name: &str) -> bool {
    !name.is_empty() && !name.ends_with(['.', ' ']) && !name.contains(['\\', '/', ':', '*', '?', '"', '<', '>', '|'])
}

fn allowed(game: &Game) -> bool {
    game.manifest.starts_with(GAMES)
        && game.manifest.ends_with("/manifest.json")
        && plain(&game.product)
        && game.data.iter().all(|name| plain(name) && !SHARED.contains(&name.to_ascii_lowercase().as_str()))
}

/// The catalogue in use.
pub fn current() -> Result<Catalog, String> {
    let held = CURRENT.read().map_err(|e| e.to_string())?;
    parse(held.as_deref().ok_or("The store has not been loaded")?)
}

fn fetch() -> Result<String, String> {
    let json = crate::apps::http()
        .get(format!("{SITE}/catalog.json"))
        .config()
        .timeout_global(Some(Duration::from_secs(5)))
        .build()
        .call()
        .and_then(|mut response| response.body_mut().read_to_string())
        .map_err(|e| e.to_string())?;
    parse(&json)?;
    Ok(json)
}

#[tauri::command]
pub async fn catalog(handle: AppHandle) -> Result<Store, String> {
    let cache = crate::home::folder(&handle)?.join("catalog.json");
    spawn_blocking(move || {
        let mut fresh = true;
        let json = fetch()
            .inspect(|json| {
                // A copy that cannot be saved only matters the next time offline.
                if let Some(folder) = cache.parent() {
                    let _ = fs::create_dir_all(folder).and_then(|()| fs::write(&cache, json));
                }
            })
            .or_else(|error| {
                eprintln!("catalogue not fetched: {error}");
                fresh = false;
                fs::read_to_string(&cache)
                    .map_err(|e| e.to_string())
                    .and_then(|json| parse(&json).map(|_| json))
            })
            .map_err(|e| format!("No saved copy of the store: {e}"))?;
        *CURRENT.write().map_err(|e| e.to_string())? = Some(json.clone());
        Ok(Store { json, site: SITE, fresh })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_published_catalogue_is_accepted() {
        parse(include_str!("../../public/catalog.json")).unwrap();
    }
}
