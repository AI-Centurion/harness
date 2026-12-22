use super::*;

#[test]
fn scan_artifacts_finds_each_publish_from_its_result() {
    let dir = fresh_dir("artifacts");
    let path = dir.join("t.jsonl");
    let report = serde_json::json!({"url": "https://claude.ai/artifact/abc", "title": "Report", "slug": "report"});
    let mut lines: Vec<String> = [
        // A result before any call is pending is not read.
        mcp_result("c1", Some("T0"), text_block(report.clone()), false),
        call(Some("c1"), "mcp__claude-artifacts__publish_files", serde_json::json!({})),
        mcp_result("c1", Some("T1"), text_block(report.clone()), false),
        // The built-in tool publishes when it has no action; its result is on the record.
        call(Some("c2"), "Artifact", serde_json::json!({"file": "x"})),
        serde_json::json!({"type": "user", "timestamp": "T2", "toolUseResult": {"url": "https://claude.ai/artifact/def", "artifact_id": "id-def"},
            "message": {"content": [{"type": "tool_result", "tool_use_id": "c2", "content": "done"}]}}),
        call(Some("c3"), "Artifact", serde_json::json!({"action": "list"})),
        serde_json::json!({"type": "user", "toolUseResult": {"url": "https://claude.ai/artifact/listed"},
            "message": {"content": [{"type": "tool_result", "tool_use_id": "c3", "content": "listed"}]}}),
        call(Some("c4"), "mcp__claude-artifacts__guide", serde_json::json!({})),
        mcp_result("c4", None, text_block(serde_json::json!({"url": "https://claude.ai/artifact/guide"})), false),
        // A failed call is dropped, and a later result for it ignored.
        call(Some("c5"), "mcp__claude-artifacts__publish_version", serde_json::json!({})),
        mcp_result("c5", None, text_block(serde_json::json!({"url": "https://claude.ai/artifact/err"})), true),
        mcp_result("c5", None, text_block(serde_json::json!({"url": "https://claude.ai/artifact/late"})), false),
        call(Some("c6"), "mcp__claude-artifacts__edit_version", serde_json::json!({})),
        mcp_result("c6", None, text_block(serde_json::json!({"url": "https://evil.example/claude.ai/artifact/x"})), false),
        // An MCP result as a plain string; no title, slug or time.
        call(Some("c7"), "mcp__claude-artifacts__create_from_type", serde_json::json!({})),
        mcp_result("c7", None, serde_json::json!({"url": "https://claude.ai/artifact/ghi"}).to_string().into(), false),
        call(None, "mcp__claude-artifacts__publish_files", serde_json::json!({})),
        mcp_result("c99", None, text_block(serde_json::json!({"url": "https://claude.ai/artifact/unknown"})), false),
    ]
    .iter()
    .map(|v| format!("{v}\n"))
    .collect();
    lines.insert(3, "{\"name\":\"Artifact\" not json\n".into());
    let mut bytes: Vec<u8> = lines.concat().into_bytes();
    bytes.extend(b"\xff\xfe claude.ai/artifact/ \"name\":\"Artifact\"\n");
    std::fs::write(&path, &bytes).unwrap();
    let mut scan = ArtifactScan::default();
    scan_new_lines(&path, &mut scan);
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(
        found(&scan),
        [
            (
                "Report".into(),
                "https://claude.ai/artifact/abc".into(),
                Some("T1".into()),
                "report".into()
            ),
            (
                "https://claude.ai/artifact/def".into(),
                "https://claude.ai/artifact/def".into(),
                Some("T2".into()),
                "id-def".into()
            ),
            (
                "https://claude.ai/artifact/ghi".into(),
                "https://claude.ai/artifact/ghi".into(),
                None,
                "https://claude.ai/artifact/ghi".into()
            ),
        ]
    );
    assert_eq!(scan.offset, bytes.len() as u64);
    assert!(scan.pending.is_empty());
}

#[test]
fn scan_artifacts_leaves_a_line_still_being_written_for_the_next_poll() {
    let dir = fresh_dir("artifacts-partial");
    let path = dir.join("t.jsonl");
    let publish = format!(
        "{}\n",
        call(
            Some("c1"),
            "mcp__claude-artifacts__publish_files",
            serde_json::json!({})
        )
    );
    let done = format!(
        "{}\n",
        mcp_result(
            "c1",
            Some("T1"),
            text_block(serde_json::json!({"url": "https://claude.ai/artifact/abc"})),
            false
        )
    );
    let (head, tail) = done.split_at(done.len() / 2);
    std::fs::write(&path, format!("{publish}{head}")).unwrap();
    let mut scan = ArtifactScan::default();
    scan_new_lines(&path, &mut scan);
    assert_eq!((scan.offset, scan.found.len()), (publish.len() as u64, 0));
    std::fs::write(&path, format!("{publish}{done}")).unwrap();
    scan_new_lines(&path, &mut scan);
    assert_eq!(
        (scan.offset, found(&scan)[0].1.as_str()),
        (
            (publish.len() + done.len()) as u64,
            "https://claude.ai/artifact/abc"
        )
    );
    // Read again with nothing new: nothing is added.
    scan_new_lines(&path, &mut scan);
    assert_eq!(scan.found.len(), 1);
    // A shorter file is a new transcript: read from its start, dropping what was found.
    std::fs::write(&path, tail).unwrap();
    scan_new_lines(&path, &mut scan);
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(
        (scan.offset, scan.found.len(), scan.pending.len()),
        (tail.len() as u64, 0, 0)
    );
}

#[test]
fn scan_artifacts_of_a_missing_file_changes_nothing() {
    let mut scan = ArtifactScan {
        offset: 7,
        ..Default::default()
    };
    scan.pending.insert("c1".into(), "Artifact".into());
    scan_new_lines(
        &std::env::temp_dir().join("harness-pin-no-such-transcript.jsonl"),
        &mut scan,
    );
    assert_eq!((scan.offset, scan.pending.len()), (7, 1));
}
