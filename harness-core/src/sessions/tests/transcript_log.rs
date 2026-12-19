use super::*;

#[test]
fn transcript_log_refuses_names_that_leave_the_projects_folder() {
    let claude = fresh_dir("log-names");
    let refused =
        |id: &str, transcript: &str| transcript_log(&claude, id, transcript, Cursor::Open).err();
    let not_a_name = Some("Not a transcript name.".to_string());
    assert_eq!(refused("../x", "x"), not_a_name);
    assert_eq!(refused("", "x"), not_a_name);
    assert_eq!(refused("x", "a/../b"), not_a_name);
    assert_eq!(refused("x", "a//b"), not_a_name);
    assert_eq!(refused("x", "a.b"), not_a_name);
    std::fs::remove_dir_all(&claude).unwrap();
}

#[test]
fn transcript_log_of_a_missing_transcript_is_an_error() {
    let claude = fresh_dir("log-missing");
    write_jsonl(&claude.join(format!("projects/-x/{LOG_ID}.jsonl")), &[]);
    let got = transcript_log(&claude, LOG_ID, "other", Cursor::Open).err();
    std::fs::remove_dir_all(&claude).unwrap();
    assert_eq!(got.as_deref(), Some("The transcript could not be read."));
}

#[test]
fn transcript_log_with_both_names_fine_reads_an_empty_transcript_as_empty() {
    let got = log_of("log-empty", LOG_ID, &[]);
    assert_eq!(got, serde_json::json!([]));
}

#[test]
fn an_opened_log_holds_the_last_30_messages_and_the_calls_between_them() {
    let records = rounds(40);
    let (claude, path) = log_folder("log-open", &records);
    let (keys, start, end) = page(&claude, Cursor::Open);
    std::fs::remove_dir_all(&claude).unwrap();
    // Rounds 11 to 40: thirty texts, each with the call after it; the page starts at round 11's text.
    let want: Vec<String> = (11..=40)
        .flat_map(|i| [format!("s{i}:0"), format!("c{i}:0")])
        .collect();
    assert_eq!(keys, want);
    assert_eq!(start, line_start(&records, 1 + 10 * 3));
    assert_eq!(
        end,
        std::fs::metadata(&path).map_or(line_start(&records, records.len()), |m| m.len())
    );
}

#[test]
fn an_earlier_page_reaches_back_to_the_start_with_the_task_first() {
    let records = rounds(40);
    let (claude, _) = log_folder("log-before", &records);
    let (_, start, _) = page(&claude, Cursor::Open);
    let got = transcript_log(&claude, LOG_ID, LOG_ID, Cursor::Before(start)).unwrap();
    std::fs::remove_dir_all(&claude).unwrap();
    assert_eq!((got.start, got.end), (0, start));
    let keys: Vec<&str> = got.entries.iter().map(|e| e.key.as_str()).collect();
    let want: Vec<String> = std::iter::once("task:0".to_string())
        .chain((1..=10).flat_map(|i| [format!("s{i}:0"), format!("c{i}:0")]))
        .collect();
    assert_eq!(keys, want);
    assert_eq!(
        serde_json::to_value(&got.entries[0]).unwrap()["kind"],
        "task"
    );
}

#[test]
fn a_page_stops_at_its_oldest_message_when_another_message_comes_before() {
    // 31 messages: the page holds the last 30 and starts at the first of them, not at the start of the file.
    let records = rounds(30);
    let (claude, _) = log_folder("log-31", &records);
    let (keys, start, _) = page(&claude, Cursor::Open);
    assert_eq!((keys[0].as_str(), start), ("s1:0", line_start(&records, 1)));
    // An earlier page of only the task reaches the start; its first message is the task.
    let got = transcript_log(&claude, LOG_ID, LOG_ID, Cursor::Before(start)).unwrap();
    std::fs::remove_dir_all(&claude).unwrap();
    assert_eq!(
        serde_json::to_value(&got.entries).unwrap(),
        serde_json::json!([
            {"key": "task:0", "time": "2026-01-02T00:00:00Z", "kind": "task", "text": "Do the task"},
        ])
    );
}

#[test]
fn a_page_of_30_messages_with_records_before_them_reaches_the_start() {
    // Claude Code writes records that are not messages before the task; with no message before them the page takes them in.
    let mut records = vec![serde_json::json!({"type": "summary", "uuid": "head"})];
    records.extend(rounds(29));
    let (claude, _) = log_folder("log-head", &records);
    let (keys, start, _) = page(&claude, Cursor::Open);
    std::fs::remove_dir_all(&claude).unwrap();
    assert_eq!((keys[0].as_str(), start), ("task:0", 0));
}

#[test]
fn a_refresh_reads_only_whole_lines_written_since() {
    let records = rounds(1);
    let (claude, path) = log_folder("log-after", &records);
    let (_, _, end) = page(&claude, Cursor::Open);
    assert_eq!(page(&claude, Cursor::After(end)), (vec![], end, end));
    let next = said("s2", false, "Step 2").to_string();
    let partial = said("s3", false, "Step 3").to_string();
    appended(&path, &format!("{next}\n{}", &partial[..10]));
    let got = page(&claude, Cursor::After(end));
    let end2 = end + next.len() as u64 + 1;
    assert_eq!(got, (vec!["s2:0".to_string()], end, end2));
    // The rest of the line still being written comes with the next refresh.
    appended(&path, &format!("{}\n", &partial[10..]));
    let got = page(&claude, Cursor::After(end2));
    std::fs::remove_dir_all(&claude).unwrap();
    assert_eq!(got.0, ["s3:0"]);
}

#[test]
fn an_opened_log_leaves_out_a_line_still_being_written() {
    let records = rounds(1);
    let (claude, path) = log_folder("log-open-partial", &records);
    appended(&path, "{\"type\": \"assis");
    let (keys, start, end) = page(&claude, Cursor::Open);
    std::fs::remove_dir_all(&claude).unwrap();
    assert_eq!(keys, ["task:0", "s1:0", "c1:0"]);
    assert_eq!((start, end), (0, line_start(&records, records.len())));
}

#[test]
fn a_refresh_past_the_end_of_a_transcript_written_again_opens_it() {
    let records = rounds(1);
    let (claude, _) = log_folder("log-rewritten", &records);
    let got = page(&claude, Cursor::After(1_000_000));
    std::fs::remove_dir_all(&claude).unwrap();
    assert_eq!(
        got,
        (
            vec!["task:0".to_string(), "s1:0".into(), "c1:0".into()],
            0,
            line_start(&records, records.len())
        )
    );
}

#[test]
fn a_late_tool_result_comes_back_as_its_calls_entry() {
    let edit = serde_json::json!({"type": "assistant", "uuid": "e", "isSidechain": false, "message": {"content": [
        {"type": "tool_use", "id": "t9", "name": "Edit", "input": {"file_path": "/a.rs", "old_string": "x", "new_string": "y"}}]}});
    let (claude, path) = log_folder("log-late", &[prompt("task", false, "Do the task"), edit]);
    let open = transcript_log(&claude, LOG_ID, LOG_ID, Cursor::Open).unwrap();
    let patch = serde_json::json!([{"oldStart": 3, "lines": [" a", "-x", "+y"]}]);
    let done = serde_json::json!({"type": "user", "uuid": "d", "isSidechain": false, "toolUseResult": {"structuredPatch": patch},
        "message": {"content": [{"type": "tool_result", "tool_use_id": "t9", "content": "Edited"}]}});
    appended(&path, &format!("{done}\n"));
    let got = transcript_log(&claude, LOG_ID, LOG_ID, Cursor::After(open.end)).unwrap();
    std::fs::remove_dir_all(&claude).unwrap();
    assert_eq!(open.entries[1].key, "e:0");
    assert_eq!(
        serde_json::to_value(&got.entries).unwrap(),
        serde_json::json!([
            {"key": "e:0", "time": null, "kind": "tool", "name": "Edit", "arg": "/a.rs", "diff": patch, "result": "Edited"},
        ])
    );
}

#[test]
fn an_earlier_page_ending_on_a_call_finds_its_result_in_the_page_after() {
    // A message typed while the call ran is written before its result, so the newer page starts between them.
    let mut records = vec![
        prompt("task", false, "Do the task"),
        read_call("c0", "t0"),
        prompt("typed", false, "Also this"),
    ];
    records.push(result("r0", "t0"));
    records.extend((1..=29).map(|i| said(&format!("s{i}"), false, "Step")));
    let (claude, _) = log_folder("log-split", &records);
    let (keys, start, _) = page(&claude, Cursor::Open);
    assert_eq!(
        (keys[0].as_str(), start),
        ("typed:0", line_start(&records, 2))
    );
    let got = transcript_log(&claude, LOG_ID, LOG_ID, Cursor::Before(start)).unwrap();
    std::fs::remove_dir_all(&claude).unwrap();
    let got = serde_json::to_value(&got.entries).unwrap();
    assert_eq!(
        got[1],
        serde_json::json!({"key": "c0:0", "time": null, "kind": "tool", "name": "Read", "arg": "/a.rs", "result": "ok"})
    );
}

#[test]
fn a_refresh_whose_result_has_no_call_found_gives_nothing_for_it() {
    let (claude, path) = log_folder("log-orphan", &[prompt("task", false, "Do the task")]);
    let (_, _, end) = page(&claude, Cursor::Open);
    appended(&path, &format!("{}\n", result("r", "nowhere")));
    let got = page(&claude, Cursor::After(end));
    std::fs::remove_dir_all(&claude).unwrap();
    assert!(got.0.is_empty());
}
