//! The tools that use GitHub: cloning, creating a repository, filing a bug report or feature request, and setting
//! up a fix for one.

use super::*;

mod fix_issue;
mod fork;
mod issue_images;
pub(super) use fix_issue::*;
use fork::*;
use issue_images::*;

/// Clones the `repository` argument into project `p`'s folder and gives back where it went.
pub(super) async fn clone_github_repo(
    app: &AppHandle,
    p: &db::Project,
    args: &Value,
) -> Result<String, String> {
    let repo = github_repo(args)?;
    let cloned = command(app, "clone_repo", json!({ "id": p.id, "repo": repo })).await?;
    Ok(cloned
        .as_str()
        .ok_or("The clone gave no folder.")?
        .to_string())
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

/// The label every filed issue carries, so a triage pass over HARNESS_REPO finds the new ones.
pub(super) const TRIAGE_LABEL: &str = "triage";

/// Files a bug report or feature request in HARNESS_REPO with TRIAGE_LABEL and its kind's label, making each label
/// first when the repository lacks it. The `images` argument's screenshots are pushed to the user's fork first and
/// shown at the end of the body; when that push fails, nothing is filed.
pub(super) async fn file_issue(app: &AppHandle, args: &Value) -> Result<String, String> {
    let kind = kind_label(args)?;
    let title = format!("--title={}", text(args, "title", MAX_TITLE)?);
    let body = text(args, "body", MAX_TEXT)?.to_string();
    let images = image_paths(app, args)?;
    let home = app.path().home_dir().map_err(|e| e.to_string())?;
    let url = blocking(move || {
        let body = if images.is_empty() {
            format!("--body={body}")
        } else {
            format!("--body={body}\n\n{}", publish(&images)?)
        };
        for label in [TRIAGE_LABEL, kind] {
            label_ready(
                label,
                gh(
                    &home,
                    &[
                        "label",
                        "create",
                        label,
                        "--repo",
                        HARNESS_REPO,
                        "--description",
                        "Filed from Harness.",
                    ],
                ),
            )?;
        }
        gh(
            &home,
            &[
                "issue",
                "create",
                "--repo",
                HARNESS_REPO,
                "--label",
                TRIAGE_LABEL,
                "--label",
                kind,
                &title,
                &body,
            ],
        )
    })
    .await?;
    Ok(format!("Filed {}", url.trim()))
}

/// The label of the `kind` argument, one of KINDS.
pub(super) fn kind_label(args: &Value) -> Result<&'static str, String> {
    let kind = args["kind"].as_str();
    KINDS
        .iter()
        .find(|k| Some(k.0) == kind)
        .map(|k| k.1)
        .ok_or_else(|| "kind must be bug or feature.".to_string())
}

/// Whether `gh label create`, run without `--force` so an existing label keeps its colour, left `label` in place:
/// made, or there already.
pub(super) fn label_ready(label: &str, made: Result<String, String>) -> Result<(), String> {
    match made {
        Err(e) if !e.contains("already exists") => {
            Err(format!("Could not make the {label} label: {e}"))
        }
        _ => Ok(()),
    }
}

pub(super) async fn add_to_project(
    app: &AppHandle,
    p: &db::Project,
    path: &str,
) -> Result<String, String> {
    let added = command(
        app,
        "add_project_context",
        json!({ "id": p.id, "path": path }),
    )
    .await?;
    Ok(if added.as_bool() == Some(true) {
        format!("Added {path}.")
    } else {
        format!("{path} was already in the project.")
    })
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
            std::io::ErrorKind::NotFound => {
                "`gh` is not installed or not on the app's PATH.".to_string()
            }
            _ => e.to_string(),
        })?;
    if out.status.success() {
        return Ok(String::from_utf8_lossy(&out.stdout).into_owned());
    }
    let err = String::from_utf8_lossy(&out.stderr);
    Err(err
        .lines()
        .rev()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("gh failed.")
        .trim()
        .to_string())
}
