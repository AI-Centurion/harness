//! Finished items whose slot in the pool is gone.

use super::*;

#[test]
fn only_finished_items_whose_slot_in_the_pool_is_gone_lose_it() {
    let root = std::env::temp_dir().join(format!("harness-removed-slots-{}", std::process::id()));
    let kept = root.join("agent-1");
    std::fs::create_dir_all(&kept).unwrap();
    let gone = root.join("agent-2").to_string_lossy().into_owned();
    let at = |id, state: &str, w: &str| QueueItem {
        worktree: Some(w.into()),
        ..item(id, "p", state)
    };
    let items = [
        at(1, "done", &gone),
        at(2, "failed", &gone),
        at(3, "queued", &gone),
        at(4, "working", &gone),
        at(5, "checks", &gone),
        at(6, "talking", &gone),
        at(7, "done", &kept.to_string_lossy()),
        at(8, "done", "/nowhere/agent-2"),
        at(9, "done", "/nowhere/main-checkout"),
        item(10, "p", "done"),
    ];
    assert_eq!(removed_slot_holders(&items), vec![1, 2, 8]);
    let _ = std::fs::remove_dir_all(&root);
}
