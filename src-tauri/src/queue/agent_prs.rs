//! Which project's agent opened a pull request, and whether a pull request concerns the user in a given project.
//! Harness agents push under the user's login, so each pull request they open reads as the user's own (`mine`).

use super::*;

/// Sets `agentProject` on each pull request in `prs` that a Harness agent opened (`db::agent_prs` of its folder): the
/// project of the first item that recorded its number, or else its branch.
pub(crate) fn mark_agent_projects(prs: &mut Value, opened: &[db::AgentPr]) {
    for pr in prs.as_array_mut().into_iter().flatten() {
        let (number, head) = (pr["number"].as_i64(), pr["headRefName"].as_str());
        let by_number = opened
            .iter()
            .find(|o| o.number.is_some() && o.number == number);
        let by_branch = || {
            opened
                .iter()
                .find(|o| o.branch.is_some() && o.branch.as_deref() == head)
        };
        if let Some(o) = by_number.or_else(by_branch) {
            pr["agentProject"] = o.project.clone().into();
        }
    }
}

/// `mark_agent_projects` from the database, for the repository at `folder`.
pub(crate) fn mark_agent_projects_in(db: &Db, folder: &str, prs: &mut Value) -> Result<(), String> {
    let opened = with_db(db, |c| db::agent_prs(c, folder))?;
    mark_agent_projects(prs, &opened);
    Ok(())
}

/// Whether pull request `pr` concerns the user in project `project` by its own fields: they reviewed it or were asked
/// to, or they opened it, unless an agent of another project did (`agentProject`). A list from before these fields
/// counts every pull request.
pub(crate) fn involved_in(pr: &Value, project: &str) -> bool {
    pr["involved"] != false
        && (pr["reviewer"] == true || pr["agentProject"].as_str().is_none_or(|p| p == project))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opened(number: Option<i64>, branch: &str, project: &str) -> db::AgentPr {
        db::AgentPr {
            number,
            branch: Some(branch.into()),
            project: project.into(),
        }
    }

    #[test]
    fn marks_the_project_whose_item_recorded_the_number_or_else_the_branch() {
        let mut prs = json!([
            {"number": 1, "headRefName": "x"},
            {"number": 2, "headRefName": "y"},
            {"number": 3, "headRefName": "z"},
        ]);
        mark_agent_projects(
            &mut prs,
            &[
                opened(None, "x", "a"),
                opened(Some(1), "renamed", "b"),
                opened(None, "y", "c"),
            ],
        );
        assert_eq!(
            prs.as_array()
                .unwrap()
                .iter()
                .map(|p| p["agentProject"].clone())
                .collect::<Vec<_>>(),
            [json!("b"), json!("c"), Value::Null]
        );
    }

    #[test]
    fn another_projects_agent_pull_request_concerns_the_user_only_as_a_reviewer() {
        assert!(involved_in(
            &json!({"involved": true, "agentProject": "a"}),
            "a"
        ));
        assert!(!involved_in(
            &json!({"involved": true, "agentProject": "a"}),
            "b"
        ));
        assert!(involved_in(
            &json!({"involved": true, "reviewer": true, "agentProject": "a"}),
            "b"
        ));
        assert!(
            involved_in(&json!({"involved": true}), "b"),
            "the user's own"
        );
        assert!(
            involved_in(&json!({}), "b"),
            "a list from before the fields"
        );
        assert!(!involved_in(&json!({"involved": false}), "b"));
    }
}
