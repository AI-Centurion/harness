//! Code-quality items: one live at a time for a pull request, and their briefs.

use super::*;

fn quality(id: i64, kind: &str, folder: &str, own: i64) -> QueueItem {
    QueueItem {
        kind: Some(kind.into()),
        pr_number: Some(own),
        pr_folder: Some(folder.into()),
        merged_prs: vec![merged(7, "feat-a")],
        ..item(id, "p", "working")
    }
}

#[test]
fn any_live_code_quality_item_takes_every_step_of_its_pull_request() {
    // A `tests` item for #7 that has opened its own #12 still holds #7.
    let items = [quality(1, "tests", "/repo", 12)];
    for kind in CODE_QUALITY {
        assert_eq!(
            super::taken_by(&items, kind, "/repo", 7, "feat-a").map(|i| i.id),
            Some(1),
            "{kind}"
        );
    }
    assert!(super::taken_by(&items, "clean", "/repo", 8, "feat-b").is_none());
    assert!(super::taken_by(&items, "clean", "/other", 7, "feat-a").is_none());
    assert!(super::taken_by(&items, "change", "/repo", 7, "feat-a").is_none());
    assert!(quality_item(&[quality(1, "conflict", "/repo", 7)], "/repo", 7).is_none());
}

#[test]
fn each_code_quality_kind_has_a_brief_that_opens_a_pull_request_into_the_branch() {
    for kind in CODE_QUALITY {
        let (title, md) = super::quality_brief(kind, 7, "Add things", "feat-a").unwrap();
        assert!(title.ends_with("pull request #7: Add things"), "{title}");
        assert!(
            md.contains("#7") && md.contains("`feat-a`") && md.contains(&format!("{kind}-")),
            "{kind}: {md}"
        );
    }
    assert!(super::quality_brief("checks", 7, "t", "b").is_none());
}
