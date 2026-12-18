//! Combined conflict items: their briefs, descriptions and joined messages.

use super::*;

#[test]
fn a_combined_conflict_item_names_each_pull_request() {
    let prs = [
        conflicting(328, "fix-a"),
        db::MergedPr {
            note: "fix-a".into(),
            ..conflicting(329, "feat-b")
        },
    ];
    let brief = conflict_brief(&prs);
    assert!(brief
        .contains("- #328 (Title 328): branch `fix-a`, base branch `main`, in your working tree"));
    assert!(brief.contains(
        "- #329 (Title 329): branch `feat-b`, base branch `fix-a`, in your working tree"
    ));
    assert!(
        brief.contains("`origin/fix-a` checked out") && brief.contains("report `done` with #328")
    );
    // One with a working tree of its own is resolved there; the shared tree has the first without one checked out.
    let own = [
        db::MergedPr {
            worktree: Some("/wt/wt-3".into()),
            ..prs[0].clone()
        },
        prs[1].clone(),
    ];
    let brief = conflict_brief(&own);
    assert!(brief.contains("- #328 (Title 328): branch `fix-a`, base branch `main`, in its own working tree `/wt/wt-3`"));
    assert!(
        brief.contains("`origin/feat-b` checked out")
            && !brief.contains("`origin/fix-a` checked out")
    );
    let all = [
        own[0].clone(),
        db::MergedPr {
            worktree: Some("/wt/wt-4".into()),
            ..prs[1].clone()
        },
    ];
    assert!(!conflict_brief(&all).contains("checked out, detached"));
    // The Resolve conflicts button sends no base branch when GitHub's list lacks it.
    let unknown = [
        prs[0].clone(),
        db::MergedPr {
            note: String::new(),
            ..prs[1].clone()
        },
    ];
    assert!(conflict_brief(&unknown)
        .contains("- #329 (Title 329): branch `feat-b`, in your working tree"));
    assert_eq!(CONFLICT_TITLE, "Resolve conflicts");
    assert_eq!(
        prs_description(&prs),
        "Pull requests #328, #329: Title 328; Title 329"
    );
    assert_eq!(prs_description(&prs[..1]), "Pull request #328: Title 328");
    let combined = QueueItem {
        kind: Some("conflict".into()),
        pr_number: Some(328),
        pr_folder: Some("/repo".into()),
        merged_prs: prs.to_vec(),
        ..item(1, "p", "queued")
    };
    assert!(covers(&combined, "/repo", 329));
}

#[test]
fn a_pull_request_inside_a_combined_clean_up_counts_as_taken() {
    let combined = QueueItem {
        kind: Some("merged".into()),
        pr_number: Some(328),
        pr_folder: Some("/repo".into()),
        merged_prs: vec![merged(328, "a"), merged(329, "b")],
        ..item(1, "p", "queued")
    };
    assert!(covers(&combined, "/repo", 329));
    assert!(covers(&combined, "/repo", 328));
    assert!(!covers(&combined, "/repo", 330));
    assert!(!covers(&combined, "/other", 329));
}

#[test]
fn only_a_conflict_item_for_the_pull_request_takes_a_conflict() {
    let pr = |id: i64, kind: Option<&str>| QueueItem {
        kind: kind.map(Into::into),
        pr_number: Some(7),
        pr_folder: Some("/repo".into()),
        branch: Some("feat-a".into()),
        ..item(id, "p", "queued")
    };
    // The ticket that opened the pull request, on its branch, takes a checks fix but not a conflict.
    let ticket = [pr(1, None)];
    assert!(super::taken_by(&ticket, "conflict", "/repo", 7, "feat-a").is_none());
    assert_eq!(
        super::taken_by(&ticket, "checks", "/repo", 7, "feat-a").map(|i| i.id),
        Some(1)
    );
    let both = [pr(1, None), pr(2, Some("conflict"))];
    assert_eq!(
        super::taken_by(&both, "conflict", "/repo", 7, "feat-a").map(|i| i.id),
        Some(2)
    );
    assert!(super::taken_by(&both, "conflict", "/repo", 8, "feat-b").is_none());
    assert!(super::taken_by(&both, "change", "/repo", 7, "feat-a").is_none());
    let brief = super::conflict_brief(&[conflicting(7, "feat-a")]);
    assert!(
        brief.contains("## Approach\nResolve the conflicts in pull request #7.\n\nAfter you push")
            && brief.trim_end().ends_with("Then go on to the next."),
        "{brief}"
    );
}

#[test]
fn a_conflict_item_takes_a_new_conflict_only_while_it_can_still_act_on_it() {
    // A combined conflict item that resolved #20 and #22 earlier.
    let conflict = |id: i64, state: &str, pane: Option<&str>| QueueItem {
        kind: Some("conflict".into()),
        pr_number: Some(20),
        pr_folder: Some("/repo".into()),
        merged_prs: vec![conflicting(20, "feat-a"), conflicting(22, "feat-b")],
        worker_pane: pane.map(Into::into),
        ..item(id, "p", state)
    };
    let taken = |items: &[QueueItem]| {
        super::taken_by(items, "conflict", "/repo", 22, "feat-b").map(|i| i.id)
    };
    // Idle on its checks, its worker gone: no agent is resolving anything.
    assert_eq!(taken(&[conflict(657, "checks", None)]), None);
    assert_eq!(taken(&[conflict(657, "review", None)]), None);
    // Its worker is still kept on the checks, and is told of new conflicts.
    assert_eq!(taken(&[conflict(657, "checks", Some("%5"))]), Some(657));
    assert_eq!(taken(&[conflict(657, "working", Some("%5"))]), Some(657));
    // Not started yet: it resolves them when it starts.
    for state in ["queued", "hold", "triaging"] {
        assert_eq!(taken(&[conflict(657, state, None)]), Some(657), "{state}");
    }
    // Finished: a new item is added.
    for state in ["failed", "work_failed", "stopped"] {
        assert_eq!(taken(&[conflict(657, state, None)]), None, "{state}");
    }
    // Once a new item is added beside the idle one, the new one owns the conflict.
    assert_eq!(
        taken(&[conflict(657, "checks", None), conflict(700, "queued", None)]),
        Some(700)
    );
}

#[test]
fn a_conflict_brief_merges_each_pull_request_once_its_checks_pass_before_the_next() {
    let prs = [
        conflicting(1, "b1"),
        db::MergedPr {
            waits_for_user: true,
            ..conflicting(2, "b2")
        },
    ];
    let brief = conflict_brief(&prs);
    assert!(
        brief.contains("harness-command pr --wait")
            && brief.contains("gh pr merge <number> --squash --match-head-commit"),
        "{brief}"
    );
    assert!(brief.contains("before you go on to the next"), "{brief}");
    // One whose item waits for the user is left open for them.
    assert!(
        brief.contains("- #1 (Title 1): branch `b1`, base branch `main`, in your working tree\n"),
        "{brief}"
    );
    assert!(brief.contains("- #2 (Title 2): branch `b2`, base branch `main`, in your working tree; it waits for the user: do not merge it\n"), "{brief}");
    // A brief for one pull request says the same.
    let one = conflict_brief(&prs[..1]);
    assert!(
        one.contains("Resolve the conflicts in pull request #1.\n")
            && one.contains("gh pr merge <number>"),
        "{one}"
    );
    assert!(conflict_brief(&prs[1..])
        .contains("pull request #2; it waits for the user: do not merge it."));
}

#[test]
fn the_joined_message_says_to_merge_it_unless_it_waits_for_the_user() {
    let (c, _, items) = conflict_db("working", Some("%1"));
    join_conflict(&c, &items, "/r", &conflicting(2, "b2")).unwrap();
    let text = &db::pending_messages(&c).unwrap()[0].text;
    assert!(
        text.contains("merge it once its checks pass") && !text.contains("waits for the user"),
        "{text}"
    );
    let (c, _, items) = conflict_db("working", Some("%1"));
    join_conflict(
        &c,
        &items,
        "/r",
        &db::MergedPr {
            waits_for_user: true,
            ..conflicting(2, "b2")
        },
    )
    .unwrap();
    let text = &db::pending_messages(&c).unwrap()[0].text;
    assert!(
        text.contains("it waits for the user: do not merge it"),
        "{text}"
    );
}

#[test]
fn a_saved_pull_request_that_does_not_wait_for_the_user_saves_no_flag() {
    let json = serde_json::to_string(&conflicting(1, "b1")).unwrap();
    assert!(!json.contains("waits_for_user"), "{json}");
    let back: db::MergedPr = serde_json::from_str(&json).unwrap();
    assert!(!back.waits_for_user);
    let waits = serde_json::to_string(&db::MergedPr {
        waits_for_user: true,
        ..conflicting(1, "b1")
    })
    .unwrap();
    assert!(
        serde_json::from_str::<db::MergedPr>(&waits)
            .unwrap()
            .waits_for_user
    );
}
