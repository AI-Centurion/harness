//! What a triager's message says about the item's latest change.

use super::*;

fn triaged() -> QueueItem {
    QueueItem {
        description: Some("Fix it".into()),
        persona: Some(String::new()),
        model: Some("opus".into()),
        model_reason: Some("Hard".into()),
        size: Some("small".into()),
        category: Some("bug".into()),
        automerge: true,
        automerge_reason: Some("Tests cover it".into()),
        ..item(7, "p", "triaging")
    }
}

#[test]
fn the_current_brief_lists_the_fields_then_the_text() {
    let want = "The current brief:\n\nDescription: Fix it\nPersona: none\nModel: opus (Hard)\nSize: small\nCategory: bug\nAuto-merge: yes (Tests cover it)\n\n## Approach\nPlan\n";
    assert_eq!(current_brief(&triaged(), "\n## Approach\nPlan\n\n"), want);
    let it = QueueItem {
        persona: Some("coder".into()),
        ..item(7, "p", "triaging")
    };
    assert_eq!(current_brief(&it, ""), "The current brief:\n\nDescription: \nPersona: coder\nModel:  ()\nSize: \nCategory: \nAuto-merge: no ()\n\n\n");
}

#[test]
fn a_brief_the_user_edited_tells_the_triager_to_keep_it_ahead_of_any_report_or_note() {
    let it = QueueItem {
        brief_edited: true,
        worker_report: Some("failed".into()),
        note: Some("Shorter".into()),
        kind: Some("checks".into()),
        ..triaged()
    };
    assert_eq!(
        latest_change(&it, "CURRENT"),
        format!("\n{}", TRIAGE_EDITED.replace("{{current}}", "CURRENT"))
    );
    assert!(TRIAGE_EDITED.contains("The user edited the brief below by hand."));
}

#[test]
fn otherwise_a_report_comes_before_a_note_and_a_note_before_follow_up_work() {
    let report = QueueItem {
        worker_report: Some(" failed\n".into()),
        note: Some("Shorter".into()),
        ..triaged()
    };
    assert_eq!(
        latest_change(&report, "CURRENT"),
        format!(
            "\n{}",
            TRIAGE_REPORT
                .replace("{{report}}", "failed")
                .replace("{{current}}", "CURRENT")
        )
    );
    let note = QueueItem {
        note: Some(" Shorter ".into()),
        kind: Some("checks".into()),
        ..triaged()
    };
    assert_eq!(
        latest_change(&note, "CURRENT"),
        format!(
            "\n{}",
            TRIAGE_NOTE
                .replace("{{note}}", "Shorter")
                .replace("{{current}}", "CURRENT")
        )
    );
    let follow_up = QueueItem {
        kind: Some("checks".into()),
        ..triaged()
    };
    assert_eq!(
        latest_change(&follow_up, "CURRENT"),
        format!("\n{}", TRIAGE_FOLLOW_UP.replace("{{current}}", "CURRENT"))
    );
}

#[test]
fn a_first_triage_has_no_change_to_tell() {
    assert_eq!(latest_change(&triaged(), "CURRENT"), "");
}
