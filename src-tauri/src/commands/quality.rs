//! The Code quality menu of a pull request: which steps are ticked, which can be pressed, and whether its ticket was
//! made in Production.

use std::collections::HashSet;
use std::path::Path;

use serde::Serialize;
use serde_json::Value;
use tauri::{AppHandle, Manager};

use crate::db;
use crate::queue::{quality_item, CODE_QUALITY};
use crate::{git, with_db, Db};

/// One step of the menu: a kind in queue.rs `CODE_QUALITY`.
#[derive(Debug, PartialEq, Serialize)]
pub(crate) struct Step {
    step: &'static str,
    /// Pressed at least once.
    ticked: bool,
    /// Can be pressed: no code-quality item is live, and the step was never pressed or a commit came after its press.
    enabled: bool,
}

#[derive(Debug, Serialize)]
pub(crate) struct Status {
    /// The pull request's ticket was added while its project was in Production; the menu is hidden then.
    production: bool,
    /// The live code-quality item for the pull request, if any.
    live: Option<i64>,
    steps: Vec<Step>,
}

/// The Code quality menu's state for pull request `number` in `cwd`. A ticked step turns back on when the pull request
/// has a commit newer than its press, leaving out the commits of the code-quality items' own pull requests and the
/// commits that merged them in.
#[tauri::command]
pub(crate) async fn code_quality_status(
    app: AppHandle,
    cwd: String,
    number: i64,
) -> Result<Status, String> {
    let (production, presses, quality_prs, live) = with_db(&app.state::<Db>(), |c| {
        let items = db::all_queue_items(c)?;
        let live = quality_item(&items, &cwd, number).map(|i| i.id);
        Ok((
            db::made_in_production(c, &cwd, number)?,
            db::quality_presses(c, &cwd, number)?,
            db::quality_prs(c, &cwd, number)?,
            live,
        ))
    })?;
    let commits = if presses.is_empty() {
        Vec::new()
    } else {
        tauri::async_runtime::spawn_blocking(move || {
            later_commits(number, &quality_prs, |n| view_pr(Path::new(&cwd), n))
        })
        .await
        .map_err(|e| e.to_string())??
    };
    Ok(Status {
        production,
        live,
        steps: steps(&presses, &commits, live.is_some()),
    })
}

/// `gh pr view n --json commits,mergeCommit` in `cwd`.
fn view_pr(cwd: &Path, n: i64) -> Result<Value, String> {
    let out = git::run(
        "gh",
        cwd,
        &[
            "pr",
            "view",
            &n.to_string(),
            "--json",
            "commits,mergeCommit",
        ],
    )?;
    serde_json::from_str(&out).map_err(|e| e.to_string())
}

/// The commit dates of pull request `number`, read with `view`, without the commits of pull requests `quality_prs` or
/// the commits that merged them.
fn later_commits(
    number: i64,
    quality_prs: &[i64],
    view: impl Fn(i64) -> Result<Value, String>,
) -> Result<Vec<String>, String> {
    let mut skip = HashSet::new();
    for pr in quality_prs {
        let v = view(*pr)?;
        skip.extend(commits(&v).map(|(oid, _)| oid));
        skip.extend(v["mergeCommit"]["oid"].as_str().map(str::to_string));
    }
    Ok(commits(&view(number)?)
        .filter(|(oid, _)| !skip.contains(oid))
        .map(|(_, date)| date)
        .collect())
}

/// The `(oid, committedDate)` of each commit in a `gh pr view --json commits` answer.
fn commits(view: &Value) -> impl Iterator<Item = (String, String)> + '_ {
    view["commits"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|c| {
            Some((
                c["oid"].as_str()?.to_string(),
                c["committedDate"].as_str()?.to_string(),
            ))
        })
}

/// Each step's state from the newest press of each step (`presses`, step and time), the dates of the commits that
/// count (`commits`), and whether a code-quality item is live. Times compare to the second, as ISO 8601 UTC text.
fn steps(presses: &[(String, String)], commits: &[String], live: bool) -> Vec<Step> {
    let second = |t: &str| t.get(..19).unwrap_or(t).to_string();
    CODE_QUALITY
        .iter()
        .map(|&step| {
            let pressed = presses
                .iter()
                .find(|(s, _)| s == step)
                .map(|(_, at)| second(at));
            let renewed = pressed
                .as_ref()
                .is_none_or(|at| commits.iter().any(|d| &second(d) > at));
            Step {
                step,
                ticked: pressed.is_some(),
                enabled: !live && renewed,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests;
