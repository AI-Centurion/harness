//! What the review of leftover work is asked, and what the conversation about saved work is told.

use super::*;
use crate::git::LeftoverWork;

fn work(diff: &str) -> LeftoverWork {
    LeftoverWork { head: "h".into(), contents: "c".into(), shared_commit: "s".into(), files: vec!["a.txt".into()], diff: diff.into() }
}

#[test]
fn the_review_gets_the_item_the_leftovers_and_the_default_branchs_changes() {
    let open = QueueItem { text: "Fix it".into(), ..item(7, "p", "stopped") };
    let message = review_message(&work("+left"), "+since", Some(&open)).unwrap();
    assert_eq!(message, "## Queue item\nT7, not finished:\nFix it\n\n## Leftover work\n```diff\n+left\n```\n\n## What the default branch changed in these files since\n```diff\n+since\n```\n");
    let closed = QueueItem { archived_at: Some("2026-12-25".into()), ..open };
    assert!(review_message(&work("+left"), "+since", Some(&closed)).unwrap().contains("T7, closed:"));
    let unknown = review_message(&work("+left"), "\n", None).unwrap();
    assert!(unknown.contains("Not known.") && unknown.contains("Nothing."), "{unknown}");
}

#[test]
fn leftovers_too_long_to_review_are_not_sent() {
    let limit = "x".repeat(200_000);
    let over = format!("{limit}x");
    assert!(review_message(&work(&limit), &limit, None).is_some());
    assert_eq!(review_message(&work(&over), "", None), None);
    assert_eq!(review_message(&work(""), &over, None), None);
}

#[test]
fn leftovers_belong_to_the_newest_item_that_had_the_slot() {
    let at = |id, tree: &str| QueueItem { worktree: Some(tree.into()), ..item(id, "p", "review") };
    let items = [at(1, "/pool/wt-2-odd-yak"), at(3, "/pool/wt-2-odd-yak"), at(2, "/pool/wt-2-odd-yak"), at(4, "/pool/wt-2-calm-lynx"), item(5, "p", "review")];
    assert_eq!(last_item_in(&items, Path::new("/pool/wt-2-odd-yak")).map(|i| i.id), Some(3));
    assert_eq!(last_item_in(&items, Path::new("/pool/wt-9-odd-yak")).map(|i| i.id), None);
}

#[test]
fn the_conversation_names_the_tree_the_reason_the_place_and_the_item() {
    let text = conversation_text(Path::new("/pool/wt-2-odd-yak"), "/code/app", "A working fix.", "its uncommitted files are in the git stash with commit abc", Some(&item(7, "p", "review")));
    for part in ["wt-2-odd-yak of /code/app", "worth keeping: A working fix.", "stash with commit abc.", "[T7](https://harness.invalid/queue/7)"] {
        assert!(text.contains(part), "{part}: {text}");
    }
    assert!(conversation_text(Path::new("/pool/wt-2"), "/code/app", "r", "p", None).contains("is not known"));
}
