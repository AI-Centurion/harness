//! The tokens counted toward each pull request's branch.

use super::*;

#[test]
fn sessions_that_used_one_slot_count_toward_their_own_branch_only() {
    let dir = std::env::temp_dir().join(format!("harness-usage-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let slot = "/h/harness-harness/worktrees/repo/agent-1";
    // The first worker's last message ran after its slot was released (detached), so only its session ties it to "a".
    let first = record("m1", slot, "a", 10) + &record("m2", slot, "", 1);
    std::fs::write(dir.join("s1.jsonl"), first).unwrap();
    std::fs::write(dir.join("s2.jsonl"), record("m3", slot, "b", 100)).unwrap();
    let scans = TokenScans::default();
    let count = |branch: &str, session: &str| {
        pull_request_tokens(
            &scans,
            &[dir.clone()],
            "/repo",
            branch,
            "/h/harness-harness/worktrees/repo",
            &[session.to_string()],
        )
        .unwrap()[1]
    };
    assert_eq!(count("a", "s1"), 11);
    assert_eq!(count("b", "s2"), 100);
    std::fs::remove_dir_all(&dir).unwrap();
}
