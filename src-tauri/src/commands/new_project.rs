//! What the new project page offers to add: the person's GitHub accounts and their repositories, and the places on the
//! Mac they add folders from, with the folders in each.

use std::path::Path;

use rusqlite::Connection;
use tauri::{AppHandle, State};

use super::projects::{folders_location, list_folders, FolderOption};
use crate::git::{self, GithubOwner, OwnerRepo};
use crate::{db, home, with_db, workspace, Db};

/// The setting holding the places added on the new project page, besides the folders location, as a JSON list.
const FOLDER_PLACES: &str = "folder_places";

/// A place folders are added from, with the folders directly inside it.
#[derive(serde::Serialize)]
pub(crate) struct FolderPlace {
    /// `~` not expanded.
    location: String,
    folders: Vec<FolderOption>,
    /// Why the place could not be read; its folders are then empty.
    error: Option<String>,
}

#[tauri::command]
pub(crate) async fn github_owners(app: AppHandle) -> Result<Vec<GithubOwner>, String> {
    let home = home(&app)?;
    tauri::async_runtime::spawn_blocking(move || git::github_owners(&home)).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub(crate) async fn owner_repos(app: AppHandle, owner: String) -> Result<Vec<OwnerRepo>, String> {
    let home = home(&app)?;
    tauri::async_runtime::spawn_blocking(move || git::owner_repos(&home, &owner)).await.map_err(|e| e.to_string())?
}

/// Creates the empty private repository `name` in GitHub account `owner` and gives its `owner/name`, to clone.
#[tauri::command]
pub(crate) async fn create_github_repo(app: AppHandle, owner: String, name: String) -> Result<String, String> {
    let home = home(&app)?;
    tauri::async_runtime::spawn_blocking(move || git::create_github_repo(&home, &owner, &name)).await.map_err(|e| e.to_string())?
}

/// The folders location saved in Settings, then each place added on the new project page, once each.
fn places(c: &Connection) -> Result<Vec<String>, String> {
    let added: Vec<String> = db::get_setting(c, FOLDER_PLACES)?.and_then(|json| serde_json::from_str(&json).ok()).unwrap_or_default();
    let mut places = vec![folders_location(c)?];
    for place in added {
        if !places.contains(&place) {
            places.push(place);
        }
    }
    Ok(places)
}

#[tauri::command]
pub(crate) async fn folder_places(app: AppHandle, db: State<'_, Db>) -> Result<Vec<FolderPlace>, String> {
    let locations = with_db(&db, places)?;
    let home = home(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        locations
            .into_iter()
            .map(|location| match list_folders(&home, &location) {
                Ok(folders) => FolderPlace { location, folders, error: None },
                Err(e) => FolderPlace { location, folders: vec![], error: Some(e) },
            })
            .collect()
    })
    .await
    .map_err(|e| e.to_string())
}

/// Adds `path`, a folder the Mac's picker gave, to the places folders are added from.
#[tauri::command(async)]
pub(crate) fn add_folder_place(db: State<Db>, path: String) -> Result<(), String> {
    with_db(&db, |c| save_place(c, &path))
}

/// Saves folder `path` as a place, after the folders location and the places saved before, unless it is one already.
fn save_place(c: &Connection, path: &str) -> Result<(), String> {
    if !Path::new(path).is_dir() {
        return Err(format!("{path} is not a folder."));
    }
    let mut list = places(c)?;
    if list.iter().any(|p| p == path) {
        return Ok(());
    }
    list.push(path.to_string());
    db::set_setting(c, FOLDER_PLACES, &serde_json::to_string(&list[1..]).map_err(|e| e.to_string())?)
}

/// Creates folder `name` directly inside `location`, one of the places, and gives its path.
#[tauri::command(async)]
pub(crate) fn create_folder(app: AppHandle, db: State<Db>, location: String, name: String) -> Result<String, String> {
    let places = with_db(&db, places)?;
    new_folder(&home(&app)?, &places, &location, &name)
}

/// Folder `name` directly inside `location`, created unless it is there already, when `location` is one of `places`.
fn new_folder(home: &Path, places: &[String], location: &str, name: &str) -> Result<String, String> {
    if !places.iter().any(|p| p == location) {
        return Err(format!("{location} is not one of the places folders are added from."));
    }
    let name = name.trim();
    if name.contains('/') {
        return Err(format!("\"{name}\" cannot be a new folder's name: it must not hold a /."));
    }
    let path = workspace::folder(home, location, name)?;
    Ok(path.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests;
