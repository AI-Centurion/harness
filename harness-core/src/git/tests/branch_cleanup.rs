use super::*;

#[test]
fn clean_up_refuses_an_unknown_or_default_branch() {
    let (dir, head) = merged("refuses");
    let note = ["The branch was not cleaned up: its name or the default branch's is unknown."];
    for (branch, default) in [("", "main"), ("b", ""), ("main", "main")] {
        assert_eq!(
            super::clean_up(&dir, branch, default, default, &head, false),
            note,
            "{branch:?} {default:?}"
        );
    }
    assert!(has_branch(&dir, "b"));
    assert!(gh_calls(&dir).is_empty());
    assert!(!up_to_date(&dir));
}

#[test]
fn clean_up_from_the_default_branch_updates_it_and_deletes_both_branches() {
    let (dir, head) = merged("from-default");
    gh_answers(&dir, &format!("echo {head}"), "true");
    assert_eq!(
        super::clean_up(&dir, "b", "main", "main", &head, false),
        Vec::<String>::new()
    );
    assert!(up_to_date(&dir));
    assert!(!has_branch(&dir, "b"));
    assert_eq!(git(&dir, &["branch", "--show-current"]), "main");
    assert_eq!(gh_calls(&dir), [GH_REF, GH_DELETE]);
}

#[test]
fn clean_up_on_the_merged_branch_switches_to_the_default_branch() {
    let (dir, head) = merged("on-branch");
    git(&dir, &["checkout", "-q", "b"]);
    gh_answers(&dir, &format!("echo {}", head.to_uppercase()), "true");
    assert_eq!(
        super::clean_up(&dir, "b", "main", "main", &head.to_uppercase(), false),
        Vec::<String>::new()
    );
    assert_eq!(git(&dir, &["branch", "--show-current"]), "main");
    assert!(up_to_date(&dir));
    assert!(!has_branch(&dir, "b"));
}

#[test]
fn clean_up_keeps_the_merged_branch_checked_out_with_changes() {
    let (dir, head) = merged("on-branch-dirty");
    git(&dir, &["checkout", "-q", "b"]);
    std::fs::write(dir.join("b.txt"), "changed\n").unwrap();
    gh_answers(&dir, &format!("echo {head}"), "true");
    assert_eq!(
        super::clean_up(&dir, "b", "main", "main", &head, false),
        ["The local branch `b` was kept: it is still checked out in this folder."]
    );
    assert_eq!(git(&dir, &["branch", "--show-current"]), "b");
    assert!(
        up_to_date(&dir),
        "main is fetched into place while b is checked out"
    );
    assert_eq!(gh_calls(&dir), [GH_REF, GH_DELETE]);
}

#[test]
fn clean_up_notes_a_default_branch_that_cannot_fast_forward() {
    let (dir, head) = merged("diverged-current");
    commit(&dir, "local.txt", "local\n");
    gh_answers(&dir, &format!("echo {head}"), "true");
    let notes = super::clean_up(&dir, "b", "main", "main", &head, false);
    assert!(notes.len() == 1 && notes[0].starts_with("The local `main` was not updated (it may have diverged from GitHub's or be checked out elsewhere): "), "{notes:?}");
    assert!(!has_branch(&dir, "b"));

    let (dir, head) = merged("diverged-other");
    commit(&dir, "local.txt", "local\n");
    git(&dir, &["checkout", "-q", "--detach"]);
    gh_answers(&dir, &format!("echo {head}"), "true");
    let notes = super::clean_up(&dir, "b", "main", "main", &head, false);
    assert!(notes.len() == 1 && notes[0].starts_with("The local `main` was not updated (it may have diverged from GitHub's or be checked out elsewhere): "), "{notes:?}");
    assert!(!has_branch(&dir, "b"));
}

#[test]
fn clean_up_leaves_a_forks_branch_on_github_alone() {
    let (dir, head) = merged("fork");
    assert_eq!(
        super::clean_up(&dir, "b", "main", "main", &head, true),
        Vec::<String>::new()
    );
    assert!(gh_calls(&dir).is_empty());
    assert!(!has_branch(&dir, "b"));
}

#[test]
fn clean_up_reports_what_github_says_about_the_branch() {
    let fail = |msg: &str| format!("echo '{msg}' >&2; exit 1");
    let cases = [
        (
            "not-found",
            fail("gh: Not Found (HTTP 404)"),
            "true".to_string(),
            vec![GH_REF],
            vec![],
        ),
        (
            "ref-error",
            fail("gh: Server Error (HTTP 500)"),
            "true".to_string(),
            vec![GH_REF],
            vec!["The branch `b` was not deleted on GitHub: gh: Server Error (HTTP 500)"],
        ),
        (
            "gone",
            "echo HEAD".to_string(),
            fail("gh: Reference does not exist (HTTP 422)"),
            vec![GH_REF, GH_DELETE],
            vec![],
        ),
        (
            "delete-error",
            "echo HEAD".to_string(),
            fail("gh: Forbidden (HTTP 403)"),
            vec![GH_REF, GH_DELETE],
            vec!["The branch `b` was not deleted on GitHub: gh: Forbidden (HTTP 403)"],
        ),
    ];
    for (name, tip, delete, calls, notes) in cases {
        let (dir, head) = merged(name);
        gh_answers(&dir, &tip.replace("HEAD", &head), &delete);
        assert_eq!(
            super::clean_up(&dir, "b", "main", "main", &head, false),
            notes,
            "{name}"
        );
        assert_eq!(gh_calls(&dir), calls, "{name}");
        assert!(!has_branch(&dir, "b"), "{name}");
    }
}

#[test]
fn clean_up_keeps_both_branches_when_the_merged_commit_is_unknown() {
    let (dir, head) = merged("no-head");
    gh_answers(&dir, &format!("echo {head}"), "true");
    assert_eq!(
        super::clean_up(&dir, "b", "main", "main", "", false),
        [
            "The branch `b` was kept on GitHub: it has commits pushed after the merge.",
            "The local branch `b` was kept: it has commits that are not in the pull request."
        ]
    );
    assert_eq!(gh_calls(&dir), [GH_REF]);
    assert!(has_branch(&dir, "b"));
}

#[test]
fn clean_up_keeps_branches_with_commits_after_the_merge() {
    let (dir, head) = merged("later-commits");
    git(&dir, &["checkout", "-q", "b"]);
    let later = commit(&dir, "c.txt", "c\n");
    git(&dir, &["checkout", "-q", "main"]);
    gh_answers(&dir, &format!("echo {later}"), "true");
    assert_eq!(
        super::clean_up(&dir, "b", "main", "main", &head, false),
        [
            "The branch `b` was kept on GitHub: it has commits pushed after the merge.",
            "The local branch `b` was kept: it has commits that are not in the pull request."
        ]
    );
    assert_eq!(gh_calls(&dir), [GH_REF]);
    assert!(has_branch(&dir, "b"));
}

#[test]
fn clean_up_counts_a_tip_that_adds_nothing_to_the_default_branch_as_merged() {
    let (dir, head) = merged("adds-nothing");
    git(&dir, &["checkout", "-q", "b"]);
    git(
        &dir,
        &[
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@t",
            "merge",
            "-q",
            "--no-edit",
            "origin/main",
        ],
    );
    let tip = git(&dir, &["rev-parse", "HEAD"]);
    git(&dir, &["push", "-q", "origin", "b"]);
    git(&dir, &["checkout", "-q", "main"]);
    gh_answers(&dir, &format!("echo {tip}"), "true");
    assert_eq!(
        super::clean_up(&dir, "b", "main", "main", &head, false),
        Vec::<String>::new()
    );
    assert_eq!(gh_calls(&dir), [GH_REF, GH_DELETE]);
    assert!(!has_branch(&dir, "b"));
}

#[test]
fn clean_up_counts_a_local_tip_behind_the_merged_commit_as_merged() {
    let (dir, _) = merged("behind");
    // The merged commit is on GitHub only, as after "Update and merge": fetched by its id.
    git(&dir, &["checkout", "-q", "b"]);
    let head = commit(&dir, "later.txt", "later\n");
    git(&dir, &["push", "-q", "origin", "b"]);
    git(&dir, &["checkout", "-q", "main"]);
    git(&dir, &["reset", "-q", "--hard", "HEAD"]);
    git(&dir, &["branch", "-f", "b", "b~1"]);
    git(&dir, &["update-ref", "-d", "refs/remotes/origin/b"]);
    git(&dir, &["reflog", "expire", "--expire=now", "--all"]);
    git(&dir, &["gc", "-q", "--prune=now"]);
    assert!(!Command::new("git")
        .args(["cat-file", "-e", &format!("{head}^{{commit}}")])
        .current_dir(&dir)
        .output()
        .unwrap()
        .status
        .success());
    gh_answers(&dir, &format!("echo {head}"), "true");
    assert_eq!(
        super::clean_up(&dir, "b", "main", "main", &head, false),
        Vec::<String>::new()
    );
    assert!(!has_branch(&dir, "b"));
}

#[test]
fn clean_up_without_a_local_branch_stops_after_github() {
    let (dir, head) = merged("no-local");
    git(&dir, &["branch", "-D", "b"]);
    gh_answers(&dir, &format!("echo {head}"), "true");
    assert_eq!(
        super::clean_up(&dir, "b", "main", "main", &head, false),
        Vec::<String>::new()
    );
    assert_eq!(gh_calls(&dir), [GH_REF, GH_DELETE]);
    assert!(up_to_date(&dir));
}
