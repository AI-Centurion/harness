//! A worker's branch, working tree, prompt and command line.

use super::*;

#[test]
fn free_branch_adds_a_number_past_local_and_remote_branches() {
    let root = std::env::temp_dir().join(format!(
        "harness-queue-test-{}-free-branch",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    let (dir, origin) = (root.join("repo"), root.join("origin.git"));
    std::fs::create_dir_all(&dir).unwrap();
    let git = |d: &Path, args: &[&str]| {
        let out = std::process::Command::new("git")
            .args([
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@t",
                "-c",
                "init.defaultBranch=main",
                "-c",
                "commit.gpgsign=false",
            ])
            .args(args)
            .current_dir(d)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    };
    git(&dir, &["init", "-q"]);
    git(&dir, &["commit", "-q", "--allow-empty", "-m", "a"]);
    assert_eq!(free_branch(&dir, "add-charts"), "add-charts");
    git(&root, &["init", "-q", "--bare", "origin.git"]);
    git(&dir, &["remote", "add", "origin", origin.to_str().unwrap()]);
    git(&dir, &["branch", "add-charts"]);
    // Only on GitHub: pushed, then deleted here.
    git(&dir, &["branch", "add-charts-2"]);
    git(&dir, &["push", "-q", "origin", "add-charts-2"]);
    git(&dir, &["branch", "-D", "add-charts-2"]);
    // A longer branch that ends the same does not count.
    git(&dir, &["push", "-q", "origin", "main:x/add-charts-3"]);
    assert_eq!(free_branch(&dir, "add-charts"), "add-charts-3");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn only_a_fable_worker_is_told_how_to_add_queue_items() {
    let rules = worker_cleanup_rules(Some("fable"));
    assert!(rules.contains("queue cleanup <file>") && rules.contains("Only when your item asks"));
    for model in [Some("opus"), Some("sonnet"), None] {
        assert_eq!(worker_cleanup_rules(model), "");
    }
}

#[test]
fn branch_base_slugs_the_name_then_the_description_then_the_text() {
    let base = |name: Option<&str>, description: Option<&str>, text: &str| {
        branch_base(&QueueItem {
            name: name.map(Into::into),
            description: description.map(Into::into),
            text: text.into(),
            ..item(1, "p", "queued")
        })
    };
    assert_eq!(
        base(Some("Fix the Bar"), Some("Ignored"), "ignored"),
        "fix-the-bar"
    );
    assert_eq!(
        base(Some("  "), Some("Tidy up: Docs"), "ignored"),
        "tidy-up-docs"
    );
    assert_eq!(base(None, Some(" "), "Plain text"), "plain-text");
    assert_eq!(base(None, None, "!!"), "project");
}

#[test]
fn branch_base_cuts_at_48_characters_and_drops_a_trailing_hyphen() {
    let base = |text: &str| {
        branch_base(&QueueItem {
            text: text.into(),
            ..item(1, "p", "queued")
        })
    };
    let exact = "a".repeat(48);
    assert_eq!(base(&exact), exact);
    assert_eq!(base(&"a".repeat(49)), exact);
    // Cut after 47 letters and a hyphen: the hyphen goes too.
    assert_eq!(base(&format!("{} b", "a".repeat(47))), "a".repeat(47));
    // Characters, not bytes: 49 two-byte letters cut to 48.
    assert_eq!(base(&"é".repeat(49)), "é".repeat(48));
}

#[test]
fn kept_worktree_prefers_the_legacy_tree_then_the_pull_requests_own() {
    let own = |b: &str, w: Option<&str>| db::MergedPr {
        worktree: w.map(Into::into),
        ..merged(1, b)
    };
    assert_eq!(
        kept_worktree(Some("/old".into()), &[own("a", Some("/wt-1"))]),
        Some("/old".into())
    );
    assert_eq!(kept_worktree(Some("/old".into()), &[]), Some("/old".into()));
    assert_eq!(
        kept_worktree(None, &[own("a", Some("/wt-1")), own("b", Some("/wt-2"))]),
        Some("/wt-1".into())
    );
    assert_eq!(
        kept_worktree(None, &[own("a", Some("/wt-1")), own("b", None)]),
        None
    );
    assert_eq!(
        kept_worktree(None, &[own("a", None), own("b", Some("/wt-2"))]),
        None
    );
    assert_eq!(kept_worktree(None, &[]), None);
}

#[test]
fn worker_prompt_for_a_new_item_gives_its_number_then_the_brief() {
    let it = QueueItem {
        text: "  do the thing \n".into(),
        description: Some("Do it".into()),
        size: Some("small".into()),
        ..item(7, "p", "queued")
    };
    assert_eq!(
        worker_prompt(&it, "do-it", false, "\n## Files\n"),
        "🐴 Item number: 7\n\nThe brief:\n\nDescription: Do it\n\n## Files\n\nThe item as the user wrote it:\n\ndo the thing\n"
    );
}

#[test]
fn worker_prompt_with_no_description_or_size_leaves_them_empty() {
    assert_eq!(
        worker_prompt(&item(7, "p", "queued"), "b", false, ""),
        "🐴 Item number: 7\n\nThe brief:\n\nDescription: \n\n\n\nThe item as the user wrote it:\n\n\n"
    );
}

#[test]
fn worker_prompt_adds_the_resume_note_the_open_pull_request_the_failure_and_the_images() {
    let it = QueueItem {
        kind: Some("checks".into()),
        pr_number: Some(12),
        pr_failure: Some("lint failed".into()),
        images: vec!["/a.png".into(), "/b.png".into()],
        ..item(7, "p", "queued")
    };
    let prompt = worker_prompt(&it, "fix-x", true, "brief");
    let head = "🐴 Item number: 7\n";
    let resume =
        "\nAn earlier worker on this item left the working tree; continue its work there.\n";
    let pr = "\nThis item works on open pull request #12. Commit on top of `origin/fix-x` and push with `git push origin HEAD:fix-x`. Make no other branch and open no new pull request; report `done` with #12.\n";
    let failed = "\nThis item's pull request is open, and its checks failed after the last worker stopped. lint failed\nOnce pushed, report `done` with the number again.\n";
    let brief = "\nThe brief:\n\nDescription: \n\nbrief\n\nThe item as the user wrote it:\n\n\n";
    let images = "\nImages that come with it; Read each one:\n- /a.png\n- /b.png\n";
    assert_eq!(prompt, format!("{head}{resume}{pr}{failed}{brief}{images}"));
}

#[test]
fn worker_prompt_names_the_open_pull_request_only_for_its_kinds_with_a_number() {
    let names_pr = |kind: Option<&str>, pr: Option<i64>| {
        worker_prompt(
            &QueueItem {
                kind: kind.map(Into::into),
                pr_number: pr,
                ..item(7, "p", "queued")
            },
            "b",
            false,
            "",
        )
        .contains("open pull request #")
    };
    assert!(names_pr(Some("checks"), Some(3)));
    assert!(names_pr(Some("conflict"), Some(3)));
    assert!(names_pr(Some("change"), Some(3)));
    assert!(!names_pr(Some("merged"), Some(3)));
    assert!(!names_pr(None, Some(3)));
    assert!(!names_pr(Some("checks"), None));
}

#[test]
fn command_tail_reads_the_prompt_file_then_adds_each_working_tree_once() {
    let own = |b: &str, w: Option<&str>| db::MergedPr {
        worktree: w.map(Into::into),
        ..merged(1, b)
    };
    assert_eq!(command_tail(None, "/wt-1", &[]), " --add-dir '/wt-1'");
    assert_eq!(
        command_tail(Some(Path::new("/p/it's.md")), "/wt-1", &[]),
        r#" "$(cat '/p/it'\''s.md' && rm '/p/it'\''s.md')" --add-dir '/wt-1'"#
    );
    assert_eq!(
        command_tail(
            None,
            "/wt-1",
            &[
                own("a", Some("/wt-1")),
                own("b", None),
                own("c", Some("/wt-3")),
                own("d", Some("/wt-4"))
            ]
        ),
        " --add-dir '/wt-1' '/wt-3' '/wt-4'"
    );
}
