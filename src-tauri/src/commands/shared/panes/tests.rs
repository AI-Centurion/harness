use super::*;
use serde_json::json;

#[test]
fn a_long_snapshot_is_cut_on_a_character_and_says_so() {
    assert_eq!(capped("short".into()), "short");
    // A 3-byte character straddles the limit, so the cut falls before it.
    let long = "a".repeat(MAX_SNAPSHOT - 1) + "€€";
    let cut = capped(long);
    assert!(cut.starts_with(&"a".repeat(MAX_SNAPSHOT - 1)));
    assert!(cut.ends_with("\n\n[Cut here: the rest is longer than Harness gives.]"));
    assert!(!cut.contains('€'));
}

fn item() -> QueueItem {
    QueueItem {
        id: 7,
        state: "queued".into(),
        text: "Add dark mode".into(),
        description: Some("Dark mode".into()),
        ..QueueItem::default()
    }
}

#[test]
fn a_queue_item_gives_each_part_its_pane_shows_that_it_has() {
    assert_eq!(
        item_text(&item(), ""),
        "# Dark mode\n\nState: queued\n\n## What was asked for\n\nAdd dark mode"
    );
    let full = QueueItem {
        note: Some("Smaller".into()),
        worker_report: Some("done\n#12".into()),
        ..item()
    };
    assert_eq!(
        item_text(&full, "## Files\n- a.rs\n"),
        "# Dark mode\n\nState: queued\n\n## What was asked for\n\nAdd dark mode\n\n## Changes asked for\n\nSmaller\n\n\
         ## The worker's report\n\ndone\n#12\n\n## Ticket\n\n## Files\n- a.rs"
    );
}

#[test]
fn a_brief_is_read_from_the_queue_and_an_archived_item_from_the_archive() {
    let c = db::open(":memory:").unwrap();
    let p = db::create_project(&c, "Harness").unwrap();
    let id = db::add_proposed_queue_item(&c, &p.id, "Add dark mode").unwrap();
    let brief = |n: i64| format!("ticket {n}");
    let snap = item_snapshot(&c, "brief", &id.to_string(), &brief).unwrap();
    assert!(snap.text.ends_with(&format!("## Ticket\n\nticket {id}")));
    assert_eq!(
        snap.link,
        Some(format!("https://harness.invalid/queue/{id}"))
    );
    assert!(item_snapshot(&c, "archived", &id.to_string(), &brief)
        .unwrap_err()
        .contains("not in the archive"));
    db::archive_queue_item(&c, id, false).unwrap();
    assert!(item_snapshot(&c, "archived", &id.to_string(), &brief).is_ok());
    assert!(item_snapshot(&c, "brief", &id.to_string(), &brief)
        .unwrap_err()
        .contains("no longer in the queue"));
    assert!(item_snapshot(&c, "brief", "seven", &brief)
        .unwrap_err()
        .contains("seven is not a queue item"));
}

#[test]
fn a_pr_key_is_a_folder_then_a_number() {
    assert_eq!(pr_key("/repo#a#12"), Ok(("/repo#a", 12)));
    assert!(pr_key("/repo#x")
        .unwrap_err()
        .contains("not a pull request"));
    assert!(pr_key("/repo").is_err());
}

fn diff_file(status: &str) -> Value {
    json!({ "path": "src/a.rs", "from": "src/old.rs", "status": status, "binary": false, "left": 0,
            "lines": [{ "kind": "hunk", "text": "@@ -1 +1 @@" }, { "kind": "del", "text": "-x" }, { "kind": "add", "text": "+y" }] })
}

#[test]
fn a_pull_request_gives_its_description_then_its_diff() {
    let pr = json!({ "number": 12, "title": "Dark mode", "url": "https://github.com/o/r/pull/12", "state": "OPEN",
                     "headRefName": "dark", "baseRefName": "main", "body": " Adds it. ", "files": [diff_file("")] });
    assert_eq!(
        pr_text(&pr),
        "# Dark mode (#12)\n\nhttps://github.com/o/r/pull/12\n\nState: OPEN\nMerges dark into main\n\n## Description\n\nAdds it.\n\n\
         ## Changes\n\n### src/a.rs\n\n```diff\n@@ -1 +1 @@\n-x\n+y\n```"
    );
    let bare = json!({ "number": 3, "body": "" });
    assert_eq!(
        pr_text(&bare),
        "#  (#3)\n\n\n\nState: \nMerges  into \n\n## Changes\n\nNo changes."
    );
}

#[test]
fn each_file_of_a_diff_says_how_it_changed() {
    assert!(files_text(&json!([diff_file("renamed")])).starts_with("### src/old.rs → src/a.rs\n"));
    assert!(files_text(&json!([diff_file("added")])).starts_with("### src/a.rs (added)\n"));
    let binary = json!([{ "path": "logo.png", "status": "", "binary": true }]);
    assert_eq!(files_text(&binary), "### logo.png\n\nA binary file.");
    let long = json!([{ "path": "a", "status": "", "lines": [], "left": 4 }]);
    assert_eq!(
        files_text(&long),
        "### a\n\n```diff\n\n```\n\n4 more lines not shown."
    );
    assert_eq!(files_text(&Value::Null), "No changes.");
}

#[test]
fn metrics_are_the_projects_figures_with_no_filters() {
    let c = db::open(":memory:").unwrap();
    let p = db::create_project(&c, "Harness").unwrap();
    let snap = metrics_snapshot(&c, &p.id).unwrap();
    assert!(snap.text.starts_with(
        "The project's metrics, over every archived item, as JSON:\n\n```json\n{\n  \"items\": 0,"
    ));
    assert_eq!(snap.link, None);
}
