//! The tools that use GitHub: cloning, creating a repository, and filing a feature request.

use super::*;

/// Clones the `repository` argument into project `p`'s folder and gives back where it went.
pub(super) async fn clone_github_repo(app: &AppHandle, p: &db::Project, args: &Value) -> Result<String, String> {
    let repo = github_repo(args)?;
    let cloned = command(app, "clone_repo", json!({ "id": p.id, "repo": repo })).await?;
    Ok(cloned.as_str().ok_or("The clone gave no folder.")?.to_string())
}

pub(super) async fn create_repository(app: &AppHandle, args: &Value) -> Result<String, String> {
    let p = project(app, args)?;
    let repo = github_repo(args)?.to_string();
    let home = app.path().home_dir().map_err(|e| e.to_string())?;
    let id = p.id.clone();
    let path = blocking(move || {
        let dir = crate::workspace::ensure(&home, &id)?;
        let dest = dir.join(git::repo_name(&repo)?);
        if dest.exists() {
            return Err(format!("{} already exists.", dest.display()));
        }
        // Always private; `--clone` clones into a folder named for the repository, in `dir`.
        gh(&dir, &["repo", "create", &repo, "--private", "--clone"])?;
        Ok(dest.to_string_lossy().into_owned())
    })
    .await?;
    add_to_project(app, &p, &path).await
}

/// The label every feature request carries, so a triage pass over FEATURE_REPO finds the new ones.
pub(super) const FEATURE_LABEL: &str = "triage";

/// Files the request in FEATURE_REPO with FEATURE_LABEL, making the label first when the repository lacks it.
pub(super) async fn request_feature(app: &AppHandle, args: &Value) -> Result<String, String> {
    let title = format!("--title={}", text(args, "title", MAX_TITLE)?);
    let body = format!("--body={}", text(args, "body", MAX_TEXT)?);
    let home = app.path().home_dir().map_err(|e| e.to_string())?;
    let url = blocking(move || {
        label_ready(gh(&home, &["label", "create", FEATURE_LABEL, "--repo", FEATURE_REPO, "--description", "A feature request to triage."]))?;
        gh(&home, &["issue", "create", "--repo", FEATURE_REPO, "--label", FEATURE_LABEL, &title, &body])
    })
    .await?;
    Ok(format!("Filed {}", url.trim()))
}

/// Whether `gh label create`, run without `--force` so an existing label keeps its colour, left the label in place:
/// made, or there already.
pub(super) fn label_ready(made: Result<String, String>) -> Result<(), String> {
    match made {
        Err(e) if !e.contains("already exists") => Err(format!("Could not make the {FEATURE_LABEL} label: {e}")),
        _ => Ok(()),
    }
}

pub(super) async fn add_to_project(app: &AppHandle, p: &db::Project, path: &str) -> Result<String, String> {
    let added = command(app, "add_project_context", json!({ "id": p.id, "path": path })).await?;
    Ok(if added.as_bool() == Some(true) { format!("Added {path}.") } else { format!("{path} was already in the project.") })
}

/// Runs `gh` in `cwd` with the arguments as given, never through a shell and never waiting for input.
pub(super) fn gh(cwd: &Path, args: &[&str]) -> Result<String, String> {
    let out = Command::new("gh")
        .args(args)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .env("GH_PROMPT_DISABLED", "1")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_SSH_COMMAND", "ssh -o BatchMode=yes")
        .output()
        .map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => "`gh` is not installed or not on the app's PATH.".to_string(),
            _ => e.to_string(),
        })?;
    if out.status.success() {
        return Ok(String::from_utf8_lossy(&out.stdout).into_owned());
    }
    let err = String::from_utf8_lossy(&out.stderr);
    Err(err.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("gh failed.").trim().to_string())
}
