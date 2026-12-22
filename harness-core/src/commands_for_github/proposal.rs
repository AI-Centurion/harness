//! Proposes the found commands as queue items, which wait for the user to add or discard them.

use std::collections::BTreeMap;
use std::path::Path;

use rusqlite::Connection;

use super::report::figures;
use super::CommandToMove;
use crate::{db, git};

/// Proposes `commands`, but for those proposed before: one queue item for each repository, in the first project with
/// it. Returns the items' numbers.
pub fn propose(conn: &Connection, commands: &[CommandToMove]) -> Result<Vec<i64>, String> {
    let mut projects: BTreeMap<String, String> = BTreeMap::new();
    for project in db::visible_projects(conn, false)? {
        for folder in &project.project_contexts {
            if let Some(repository) = git::origin_owner_name(Path::new(&folder.path)) {
                projects
                    .entry(repository)
                    .or_insert_with(|| project.id.clone());
            }
        }
    }
    let mut items = vec![];
    for (repository, project) in &projects {
        let mut new = vec![];
        for command in commands.iter().filter(|c| c.repository == *repository) {
            if db::claim_github_proposal(conn, repository, command.name)? {
                new.push(command);
            }
        }
        if !new.is_empty() {
            items.push(db::add_proposed_queue_item(
                conn,
                project,
                &proposal(repository, &new),
            )?);
        }
    }
    Ok(items)
}

/// The queue item that proposes moving `commands` of `repository`.
fn proposal(repository: &str, commands: &[&CommandToMove]) -> String {
    let names = commands
        .iter()
        .map(|c| c.name)
        .collect::<Vec<_>>()
        .join(", ");
    let entries: String = commands
        .iter()
        .map(|c| format!("\n\n{}\n{}", c.name, figures(c)))
        .collect();
    format!(
        "Run {repository}'s {names} on GitHub instead of this Mac\n\n\
         Harness recorded what agents' commands cost and found these to move:{entries}\n\n\
         Let `harness-command run-on-github` accept each one that needs no Mac, no secret, no local server and no file \
         outside the repository, and that changes no file an agent needs back. Run each on GitHub on a commit already \
         tested here: the results must match. Report the measured times beside the figures above."
    )
}
