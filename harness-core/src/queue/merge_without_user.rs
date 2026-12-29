//! Which pull requests merge with nothing more from the user, and why: the rule Harness merges by (`harness_merges`)
//! and the reason the queue shows as a 🔥 (`merge_without_user_reason`).

use super::is_code_quality;
use crate::db::QueueItem;

/// `merge_requested` while Harness waits for the checks of a pull request the user pressed merge on (prs.rs
/// `wait_to_merge`). The wait lives in memory, so it ends with the app.
pub const HARNESS_WAIT: &str = "harness_wait";
/// `merge_requested` once the user turned on GitHub's auto-merge for the pull request, which goes on without Harness.
pub const GITHUB_AUTO_MERGE: &str = "github_auto_merge";
/// `merge_requested` while Harness has turned that auto-merge off, until the pull request shows its screenshots.
pub const GITHUB_AUTO_MERGE_HELD: &str = "github_auto_merge_held";

/// Whether Harness merges `item`'s pull request once its checks pass: automerge is on, or it is a code-quality item
/// whose pull requests do not wait for the user (`no_automerge`); never once its worker stopped automerge
/// (`automerge_stop_reason`).
pub fn harness_merges(item: &QueueItem) -> bool {
    item.automerge_stop_reason.is_none() && (item.automerge || (is_code_quality(item.kind.as_deref()) && !item.no_automerge))
}

/// Why `item`'s pull request merges, or merged, with nothing more from the user: `automerge`, `code_quality`,
/// `harness_wait` or `github_auto_merge`; None when the user still has to merge it. Unlike `merges_itself` it does
/// not ask whether the pull request is open, so the reason stays once it has merged.
pub fn merge_without_user_reason(item: &QueueItem) -> Option<&'static str> {
    if harness_merges(item) {
        return Some(if item.automerge { "automerge" } else { "code_quality" });
    }
    match item.merge_requested.as_deref() {
        Some(HARNESS_WAIT) => Some(HARNESS_WAIT),
        Some(GITHUB_AUTO_MERGE) => Some(GITHUB_AUTO_MERGE),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(kind: Option<&str>) -> QueueItem {
        QueueItem { kind: kind.map(str::to_string), ..QueueItem::default() }
    }

    #[test]
    fn automerge_wins_over_every_other_reason() {
        let on = QueueItem { automerge: true, merge_requested: Some(HARNESS_WAIT.into()), ..item(Some("deklonk")) };
        assert_eq!(merge_without_user_reason(&on), Some("automerge"));
    }

    #[test]
    fn a_stopped_item_merges_only_when_the_user_pressed_merge() {
        let stopped = QueueItem { automerge_stop_reason: Some("A question".into()), ..item(Some("deklonk")) };
        assert!(!harness_merges(&stopped));
        assert_eq!(merge_without_user_reason(&stopped), None);
        assert_eq!(merge_without_user_reason(&QueueItem { merge_requested: Some(HARNESS_WAIT.into()), ..stopped }), Some(HARNESS_WAIT));
    }

    #[test]
    fn a_code_quality_item_merges_unless_it_waits_for_the_user() {
        assert_eq!(merge_without_user_reason(&item(Some("tests"))), Some("code_quality"));
        assert_eq!(merge_without_user_reason(&QueueItem { no_automerge: true, ..item(Some("tests")) }), None);
        assert_eq!(merge_without_user_reason(&item(Some("conflict"))), None);
    }

    #[test]
    fn a_pressed_merge_gives_its_kind_and_anything_else_gives_none() {
        // Held back, it does not merge until its screenshots are there.
        assert_eq!(merge_without_user_reason(&QueueItem { merge_requested: Some(GITHUB_AUTO_MERGE_HELD.into()), ..item(None) }), None);
        for kind in [HARNESS_WAIT, GITHUB_AUTO_MERGE] {
            assert_eq!(merge_without_user_reason(&QueueItem { merge_requested: Some(kind.into()), ..item(None) }), Some(kind));
        }
        assert_eq!(merge_without_user_reason(&QueueItem { merge_requested: Some("other".into()), ..item(None) }), None);
        assert_eq!(merge_without_user_reason(&item(None)), None);
    }
}
