use super::*;

/// Item `id` in state `state` on branch `branch`, its pull request in `/repo`, with a worker pane.
fn on_branch(id: i64, state: &str, branch: &str) -> QueueItem {
    QueueItem {
        branch: Some(branch.into()),
        pr_folder: Some("/repo".into()),
        worker_pane: Some(format!("%{id}")),
        ..item(id, "p", state)
    }
}

fn found(items: &[QueueItem]) -> Option<i64> {
    super::branch_agent(items, "/repo", "feat-a", |_| None).map(|i| i.id)
}

#[test]
fn a_live_agent_on_the_branch_is_found() {
    for state in ["working", "checks", "talking"] {
        assert_eq!(found(&[on_branch(1, state, "feat-a")]), Some(1), "{state}");
    }
}

#[test]
fn an_ended_archived_or_paneless_agent_or_another_branch_is_not() {
    assert_eq!(found(&[on_branch(1, "working", "feat-b")]), None);
    assert_eq!(
        found(&[QueueItem {
            worker_pane: None,
            ..on_branch(1, "working", "feat-a")
        }]),
        None
    );
    assert_eq!(
        found(&[QueueItem {
            archived_at: Some("now".into()),
            ..on_branch(1, "working", "feat-a")
        }]),
        None
    );
    for state in ["queued", "review", "done", "failed"] {
        assert_eq!(found(&[on_branch(1, state, "feat-a")]), None, "{state}");
    }
    assert_eq!(
        super::branch_agent(&[on_branch(1, "working", "")], "/repo", "", |_| None).map(|i| i.id),
        None
    );
}

#[test]
fn the_copy_is_its_pull_requests_folder_or_its_working_trees_checkout() {
    let elsewhere = QueueItem {
        pr_folder: Some("/other".into()),
        ..on_branch(1, "working", "feat-a")
    };
    assert_eq!(found(std::slice::from_ref(&elsewhere)), None);
    let no_pr = QueueItem {
        pr_folder: None,
        ..on_branch(2, "working", "feat-a")
    };
    assert_eq!(
        super::branch_agent(std::slice::from_ref(&no_pr), "/repo", "feat-a", |_| Some(
            "/repo".into()
        ))
        .map(|i| i.id),
        Some(2)
    );
    assert_eq!(
        super::branch_agent(std::slice::from_ref(&no_pr), "/repo", "feat-a", |_| Some(
            "/other".into()
        ))
        .map(|i| i.id),
        None
    );
}
