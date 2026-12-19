//! Reading back what the hooks wrote for a session.

use super::*;

const ID: &str = "0f6c2b1e-0000-4000-8000-000000000003";

/// A fresh usage folder and transcript folder, with a compaction of session `ID` started `ago` seconds ago and its
/// transcript holding `records`.
fn compaction(name: &str, ago: f64, records: &[Value]) -> (PathBuf, PathBuf, PathBuf) {
    let folder = case(&format!("compacting-{name}"));
    let (usage, transcripts) = (folder.join("usage"), folder.join("records"));
    std::fs::create_dir_all(usage.join("compacts")).unwrap();
    std::fs::create_dir_all(&transcripts).unwrap();
    let at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs_f64()
        - ago;
    std::fs::write(compact_file(&usage, ID), at.to_string()).unwrap();
    let text: String = records.iter().map(|r| r.to_string() + "\n").collect();
    std::fs::write(transcripts.join(format!("{ID}.jsonl")), text).unwrap();
    (folder, usage, transcripts)
}

const BEFORE: &str = "2000-01-01T00:00:00Z";
const AFTER: &str = "2099-01-01T00:00:00Z";

fn boundary(time: &str) -> Value {
    json!({"type": "system", "subtype": "compact_boundary", "timestamp": time})
}

fn turn(kind: &str, time: &str) -> Value {
    json!({"type": kind, "timestamp": time, "message": {"model": "claude-opus", "content": "x"}})
}

#[test]
fn a_started_compaction_is_running_until_its_boundary_is_written() {
    let (folder, usage, records) =
        compaction("running", 5.0, &[turn("user", BEFORE), boundary(BEFORE)]);
    assert!(
        compacting(&usage, &records, ID),
        "an older boundary is an earlier compaction's"
    );
    assert!(
        compacting(&usage, &records, ID),
        "reading the record keeps it"
    );
    std::fs::write(
        records.join(format!("{ID}.jsonl")),
        boundary(AFTER).to_string() + "\n",
    )
    .unwrap();
    assert!(!compacting(&usage, &records, ID));
    assert!(
        !compact_file(&usage, ID).exists(),
        "an ended compaction is forgotten"
    );
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn a_prompt_or_reply_after_the_start_ends_a_cancelled_compaction() {
    for kind in ["user", "assistant"] {
        let (folder, usage, records) =
            compaction(&format!("cancelled-{kind}"), 5.0, &[turn(kind, AFTER)]);
        assert!(!compacting(&usage, &records, ID), "{kind}");
        std::fs::remove_dir_all(&folder).unwrap();
    }
    // The summary that follows the boundary, and a slash command's own record, are no such turn.
    let summary = json!({"type": "user", "isCompactSummary": true, "timestamp": AFTER, "message": {"content": "summary"}});
    let command = json!({"type": "user", "timestamp": AFTER, "message": {"content": "<command-name>/compact</command-name>"}});
    let (folder, usage, records) = compaction("summary", 5.0, &[summary, command]);
    assert!(compacting(&usage, &records, ID));
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn a_compaction_older_than_the_limit_is_no_longer_running() {
    let (folder, usage, records) = compaction("stale", COMPACT_LIMIT + 1.0, &[]);
    assert!(!compacting(&usage, &records, ID));
    assert!(!compact_file(&usage, ID).exists());
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn no_record_or_a_name_that_is_no_session_id_is_not_compacting() {
    let (folder, usage, records) = compaction("none", 5.0, &[]);
    assert!(!compacting(
        &usage,
        &records,
        "0f6c2b1e-0000-4000-8000-000000000004"
    ));
    assert!(!compacting(&usage, &records, "../x"));
    std::fs::remove_dir_all(&folder).unwrap();
}
