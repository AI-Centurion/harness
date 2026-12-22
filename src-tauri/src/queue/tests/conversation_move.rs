use super::*;

#[test]
fn the_handoff_message_names_the_project_both_files_and_each_branch_with_its_command() {
    let (t, s) = (
        Path::new("/d/conversation-moves/7.md"),
        Path::new("/c/projects/x/s1.jsonl"),
    );
    let branches = [
        BranchInProgress {
            branch: "fix-a".into(),
            pr: Some("https://github.com/o/r/pull/3".into()),
        },
        BranchInProgress {
            branch: "fix-b".into(),
            pr: None,
        },
    ];
    assert_eq!(
        handoff_message("Alpha", t, s, &branches),
        "This conversation continues one that ran in project Alpha; Harness moved it here.\n\n\
         To get up to speed, read the previous conversation: its user and agent messages, without tool calls, are in /d/conversation-moves/7.md.\n\
         If you need more, the full Claude session file, with every tool call and its output, is /c/projects/x/s1.jsonl.\n\n\
         Branches it had in progress; run the command shown to pick one up:\n\
         - fix-a (pull request https://github.com/o/r/pull/3): `harness-command worktree fix-a`\n\
         - fix-b: `harness-command worktree fix-b`"
    );
    assert!(handoff_message("Alpha", t, s, &[])
        .ends_with("/c/projects/x/s1.jsonl.\n\nIt had no branch in progress."));
}

#[test]
fn the_transcript_file_holds_only_the_messages() {
    let dir =
        std::env::temp_dir().join(format!("harness-conversation-move-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let session = dir.join("s1.jsonl");
    std::fs::write(&session, "{\"type\":\"user\",\"message\":{\"content\":\"Hi\"}}\n{\"type\":\"assistant\",\"message\":{\"content\":[{\"type\":\"tool_use\"},{\"type\":\"text\",\"text\":\"Hello\"}]}}\n").unwrap();
    let path = write_transcript(&dir, 7, &session).unwrap();
    assert_eq!(path, dir.join("conversation-moves/7.md"));
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "## User\n\nHi\n\n## Agent\n\nHello\n"
    );
    assert!(write_transcript(&dir, 8, &dir.join("gone.jsonl"))
        .unwrap_err()
        .starts_with("could not read"));
}
