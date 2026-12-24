//! Which project's agent opened a pull request, and whether a pull request concerns the user in a given project.
//! Harness agents push under the user's login or, on GitHub runners, under a bot account, so neither `mine` nor
//! `involved` tells their pull requests apart: `agentProject` alone does.

use super::*;
use super::repo_copies::copies_of;

/// Sets `agentProject` on each pull request in `prs` that a Harness agent opened (`db::agent_prs` of its repository):
/// the project of the first item that recorded its number, or else that worked on its branch. An
/// item added to follow up on a pull request (`follow_up`) counts only when no other item is on it.
pub(crate) fn mark_agent_projects(prs: &mut Value, opened: &[db::AgentPr]) {
    for pr in prs.as_array_mut().into_iter().flatten() {
        let (number, head) = (pr["number"].as_i64(), pr["headRefName"].as_str());
        let first_on_it = |follow_up: bool| {
            let mut items = opened.iter().filter(|o| o.follow_up == follow_up);
            let by_number = items.clone().find(|o| o.number.is_some() && o.number == number);
            by_number.or_else(|| items.find(|o| o.branches.iter().any(|b| Some(b.as_str()) == head)))
        };
        if let Some(o) = first_on_it(false).or_else(|| first_on_it(true)) {
            pr["agentProject"] = o.project.clone().into();
        }
    }
}

/// The pull requests agents opened in the repository at `folder`, from any project's clone of it (`copies_of`).
fn opened_in_repository(db: &Db, folder: &str) -> Result<Vec<db::AgentPr>, String> {
    let projects = with_db(db, |c| db::list_projects(c, true))?;
    // `folder` itself too: a pull request's folder may have left every project since.
    let mut folders = vec![folder.to_string()];
    folders.extend(copies_of(&projects, folder).into_iter().map(|(_, f)| f));
    with_db(db, |c| db::agent_prs(c, &folders))
}

/// `mark_agent_projects` from the database, for the repository at `folder`.
pub(crate) fn mark_agent_projects_in(db: &Db, folder: &str, prs: &mut Value) -> Result<(), String> {
    let opened = opened_in_repository(db, folder)?;
    mark_agent_projects(prs, &opened);
    Ok(())
}

/// `mark_agent_projects` with the pull requests agents opened in the repository at `folder`, read now, for the git
/// functions that read the list themselves (`git::conflicting_open`, the clean-up after a merge). A database error
/// marks none.
pub(crate) fn agent_project_marker(db: &Db, folder: &str) -> impl Fn(&mut Value) + Send + 'static {
    let opened = opened_in_repository(db, folder).unwrap_or_default();
    move |prs| mark_agent_projects(prs, &opened)
}

/// Whether pull request `pr` concerns the user in project `project` by its own fields: an agent of this project opened
/// it (`agentProject`), whichever account it pushed as; or the user's login is involved and they reviewed it or were
/// asked to, or no agent of another project opened it. A list from before these fields counts every pull request.
pub(crate) fn involved_in(pr: &Value, project: &str) -> bool {
    let agent_project = pr["agentProject"].as_str();
    agent_project == Some(project) || (pr["involved"] != false && (pr["reviewer"] == true || agent_project.is_none()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opened(number: Option<i64>, branch: &str, project: &str) -> db::AgentPr {
        db::AgentPr { number, branches: vec![branch.into()], project: project.into(), follow_up: false }
    }

    #[test]
    fn marks_the_project_whose_item_recorded_the_number_or_else_the_branch() {
        let mut prs = json!([
            {"number": 1, "headRefName": "x"},
            {"number": 2, "headRefName": "y"},
            {"number": 3, "headRefName": "z"},
        ]);
        mark_agent_projects(&mut prs, &[opened(None, "x", "a"), opened(Some(1), "renamed", "b"), opened(None, "y", "c")]);
        assert_eq!(prs.as_array().unwrap().iter().map(|p| p["agentProject"].clone()).collect::<Vec<_>>(), [json!("b"), json!("c"), Value::Null]);
    }

    #[test]
    fn an_item_that_follows_up_on_a_pull_request_counts_only_when_no_other_is_on_it() {
        let mut prs = json!([{"number": 184, "headRefName": "x"}, {"number": 185, "headRefName": "y"}]);
        let conflicts = |number: i64, branch: &str| db::AgentPr { follow_up: true, ..opened(Some(number), branch, "crm") };
        mark_agent_projects(&mut prs, &[conflicts(184, "x"), conflicts(185, "y"), opened(None, "x", "desk")]);
        assert_eq!((&prs[0]["agentProject"], &prs[1]["agentProject"]), (&json!("desk"), &json!("crm")));
    }

    #[test]
    fn another_projects_agent_pull_request_concerns_the_user_only_as_a_reviewer() {
        assert!(involved_in(&json!({"involved": true, "agentProject": "a"}), "a"));
        assert!(!involved_in(&json!({"involved": true, "agentProject": "a"}), "b"));
        assert!(involved_in(&json!({"involved": true, "reviewer": true, "agentProject": "a"}), "b"));
        assert!(involved_in(&json!({"involved": true}), "b"), "the user's own");
        assert!(involved_in(&json!({}), "b"), "a list from before the fields");
        assert!(!involved_in(&json!({"involved": false}), "b"));
    }

    #[test]
    fn an_agent_pull_request_opened_as_a_bot_account_concerns_the_user_in_the_agents_project_only() {
        let by_bot = json!({"involved": false, "agentProject": "a"});
        assert!(involved_in(&by_bot, "a"));
        assert!(!involved_in(&by_bot, "b"));
        assert!(!involved_in(&json!({"involved": false}), "a"), "no agent opened it");
    }
}
