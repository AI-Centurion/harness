//! Plugins and the requests to allow them.

use super::*;

/// The plugins for the Personas tab: the organization's, the user's, and which persona may load which.
#[tauri::command(async)]
pub(crate) fn get_plugins(app: AppHandle, db: State<Db>) -> Result<plugins::View, String> {
    let home = home(&app)?;
    with_db(&db, |c| plugins::view(c, &home))
}

/// The plugins an agent's start found that the user has not answered for yet.
#[tauri::command(async)]
pub(crate) fn pending_plugins(app: AppHandle, db: State<Db>) -> Result<Vec<String>, String> {
    let home = home(&app)?;
    with_db(&db, |c| plugins::pending(c, &home))
}

/// The user's answer for a new plugin: `allow` lets every persona's agents load it from now on.
#[tauri::command(async)]
pub(crate) fn decide_plugin(
    app: AppHandle,
    db: State<Db>,
    id: String,
    allow: bool,
) -> Result<(), String> {
    let home = home(&app)?;
    with_db(&db, |c| {
        let names: Vec<String> = personas::load(c)?
            .personas
            .into_iter()
            .map(|p| p.name)
            .collect();
        plugins::decide(c, &home, &id, allow, &names)
    })
}
