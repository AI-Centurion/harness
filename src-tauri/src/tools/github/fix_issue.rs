//! `fix_issue`: sets up fixing a filed HARNESS_REPO issue on this Mac. Forks HARNESS_REPO (or reuses the fork),
//! brings the fork's main up to date, clones the fork into the project that holds it (a new "Harness" project when
//! none does), and adds the issue to that project's queue, where it is triaged like any task.

use super::*;

/// The name of the project made when no project holds a clone of the fork.
const PROJECT_NAME: &str = "Harness";

pub(in crate::tools) async fn fix_issue(app: &AppHandle, args: &Value) -> Result<String, String> {
    let number = issue_number(args)?;
    let home = crate::home(app)?;
    let (issue, fork) = blocking(move || {
        let issue = Issue::read(&home, number)?;
        let (login, fork) = fork_harness()?;
        sync_main(&login, &fork)?;
        Ok((issue, fork))
    })
    .await?;
    let p = fork_project(app, &fork).await?;
    send_text(
        app,
        "add_task",
        &json!({ "id": p.id, "text": issue.task_text(number) }),
    )
    .await?;
    Ok(format!(
        "Forked {HARNESS_REPO} as {fork} (or reused it) and brought its main up to date. Project {} (id {}) holds the \
         fork's clone; #{number} is in its queue, where it is triaged before a worker picks it up.",
        p.name, p.id
    ))
}

/// The `issue` argument.
fn issue_number(args: &Value) -> Result<u64, String> {
    args["issue"]
        .as_u64()
        .filter(|n| *n > 0)
        .ok_or("issue must be the issue's number, from the link file_issue gave.".into())
}

/// The project with a clone of `fork` among its project contexts; else a new PROJECT_NAME project with `fork` cloned
/// into it.
async fn fork_project(app: &AppHandle, fork: &str) -> Result<db::Project, String> {
    let projects = with_db(&app.state::<Db>(), |c| db::list_projects(c, false))?;
    let wanted = fork.to_string();
    let found =
        blocking(move || Ok(projects.into_iter().find(|p| holds_clone_of(p, &wanted)))).await?;
    if let Some(p) = found {
        return Ok(p);
    }
    let made = command(app, "create_project", json!({ "name": PROJECT_NAME })).await?;
    let p = project(app, &json!({ "id": made["id"] }))?;
    let path = command(app, "clone_repo", json!({ "id": p.id, "repo": fork })).await?;
    add_to_project(app, &p, path.as_str().ok_or("The clone gave no folder.")?).await?;
    Ok(p)
}

/// Whether one of `p`'s project contexts is a clone of GitHub's `repo`.
fn holds_clone_of(p: &db::Project, repo: &str) -> bool {
    p.project_contexts
        .iter()
        .any(|f| git::origin_is(Path::new(&f.path), repo))
}

/// The title, link and body of a HARNESS_REPO issue.
struct Issue {
    title: String,
    url: String,
    body: String,
}

impl Issue {
    fn read(home: &Path, number: u64) -> Result<Issue, String> {
        let json = gh(
            home,
            &[
                "issue",
                "view",
                &number.to_string(),
                "--repo",
                HARNESS_REPO,
                "--json",
                "title,url,body,state",
            ],
        )?;
        let found: Value = serde_json::from_str(&json).map_err(|e| e.to_string())?;
        if found["state"] == "CLOSED" {
            return Err(format!("#{number} is closed."));
        }
        let field = |key: &str| found[key].as_str().unwrap_or_default().to_string();
        Ok(Issue {
            title: field("title"),
            url: field("url"),
            body: field("body"),
        })
    }

    /// The queue task for the issue, cut to MAX_TEXT bytes.
    fn task_text(&self, number: u64) -> String {
        let text = format!(
            "Fix [#{number}]({}): {}\n\n{}",
            self.url, self.title, self.body
        );
        let mut end = text.len().min(MAX_TEXT);
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        text[..end].trim_end().to_string()
    }
}

#[cfg(test)]
mod tests;
