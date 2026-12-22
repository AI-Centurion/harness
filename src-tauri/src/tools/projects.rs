//! The project tools: list, create, rename, archive, production, and adding folders.

use super::*;

pub(super) async fn list_projects(app: &AppHandle) -> Result<String, String> {
    let app = app.clone();
    blocking(move || {
        let projects = with_db(&app.state::<Db>(), |c| db::visible_projects(c, true))?;
        let paused = with_db(&app.state::<Db>(), crate::queue::paused)?;
        let list: Vec<Value> = projects
            .iter()
            .map(|p| {
                json!({
                    "id": p.id,
                    "name": p.name,
                    "archived": p.archived,
                    "production": p.production,
                    "paused": paused.contains(&p.id),
                    "project_contexts": p.project_contexts.iter().map(|f| &f.path).collect::<Vec<_>>(),
                })
            })
            .collect();
        Ok(Value::from(list).to_string())
    })
    .await
}

pub(super) async fn create_project(app: &AppHandle, args: &Value) -> Result<String, String> {
    let name = db::validate_name(text(args, "name", MAX_TITLE)?)?;
    let p = command(app, "create_project", json!({ "name": name })).await?;
    Ok(json!({ "id": p["id"], "name": p["name"] }).to_string())
}

pub(super) async fn rename_project(app: &AppHandle, args: &Value) -> Result<String, String> {
    let p = project(app, args)?;
    let name = db::validate_name(text(args, "name", MAX_TITLE)?)?;
    command(app, "rename_project", json!({ "id": p.id, "name": name })).await?;
    Ok(format!("Renamed to {name}."))
}

pub(super) fn set_project_production(app: &AppHandle, args: &Value) -> Result<String, String> {
    let p = project(app, args)?;
    let production = args["production"]
        .as_bool()
        .ok_or("production must be true or false.")?;
    crate::commands::projects::set_project_production(app.state::<Db>(), p.id, production)?;
    Ok(production_reply(production))
}

pub(super) fn production_reply(production: bool) -> String {
    String::from(if production {
        "Set to production quality."
    } else {
        "Set to prototype."
    })
}

pub(super) async fn add_project_context(app: &AppHandle, args: &Value) -> Result<String, String> {
    let p = project(app, args)?;
    let given = text(args, "repository", 4096)?;
    let path = if names_folder(given) {
        local_folder(app, given).await?
    } else {
        clone_github_repo(app, &p, args).await?
    };
    add_to_project(app, &p, &path).await
}

/// Whether `add_project_context` takes `given` as a folder on this Mac (an absolute path or a plain name) rather than `owner/name`.
pub(super) fn names_folder(given: &str) -> bool {
    given.starts_with('/') || !given.contains('/')
}

/// The folder `given` names, made in the folders location when it does not exist yet.
pub(super) async fn local_folder(app: &AppHandle, given: &str) -> Result<String, String> {
    let given = given.to_string();
    let home = app.path().home_dir().map_err(|e| e.to_string())?;
    // As Settings shows it, the default included.
    let saved = with_db(
        &app.state::<Db>(),
        crate::commands::projects::folders_location,
    )?;
    let path = blocking(move || crate::workspace::folder(&home, &saved, &given)).await?;
    Ok(path.to_string_lossy().into_owned())
}

/// `archive_project` or `unarchive_project`, which are also the window commands' names.
pub(super) async fn set_archived(
    app: &AppHandle,
    name: &str,
    args: &Value,
) -> Result<String, String> {
    let p = project(app, args)?;
    command(app, name, json!({ "id": p.id })).await?;
    Ok("Done.".into())
}
