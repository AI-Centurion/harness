//! The Raw prompt tab's rows of a session's first request before and after trimming, and why there are none.

use super::*;

const BEFORE: &str = r#"{"system":[{"type":"text","text":"You are Claude.\n# Memory\nold notes\n# Tone\nBe brief."}],
"messages":[{"role":"user","content":[{"type":"text","text":"hi"},{"type":"text","text":"reminder"}]}],
"tools":[{"name":"Agent"},{"name":"Bash","input_schema":{}}]}"#;
const AFTER: &str = r#"{"system":[{"type":"text","text":"You are Claude.\n# Tone\nBe brief."}],
"messages":[{"role":"user","content":[{"type":"text","text":"hi"}]}],"tools":[{"name":"Bash","input_schema":{}}]}"#;

#[test]
fn readable_text_has_the_system_blocks_the_messages_and_the_tool_names() {
    let text = readable_text(BEFORE.as_bytes());
    assert_eq!(text, "=== system 1 ===\nYou are Claude.\n# Memory\nold notes\n# Tone\nBe brief.\n=== user message 1 ===\nhi\nreminder\n=== tools ===\nAgent\nBash\n");
    assert_eq!(readable_text(br#"{"system":"plain","messages":[{"role":"user","content":"yo"}]}"#), "=== system 1 ===\nplain\n=== user message 1 ===\nyo\n");
    assert_eq!(readable_text(br#"{"messages":[{"role":"user","content":"no system"}]}"#), "=== user message 1 ===\nno system\n");
    assert_eq!(readable_text(b"not json"), "not json");
}

#[test]
fn the_rows_line_up_every_line_and_pair_the_cut_and_added_lines_of_a_change() {
    let old: String = (1..=5).map(|n| format!("{n}\n")).collect();
    let new = old.replacen("2\n", "two\n", 1).replace("4\n", "");
    let rows: Vec<(RowKind, Option<String>, Option<String>)> = diff_rows(&old, &new, &[]).into_iter().map(|r| (r.kind, r.before, r.after)).collect();
    let s = |t: &str| Some(t.to_string());
    assert_eq!(rows, [
        (RowKind::Same, s("1"), s("1")),
        (RowKind::Changed, s("2"), s("two")),
        (RowKind::Same, s("3"), s("3")),
        (RowKind::Cut, s("4"), None),
        (RowKind::Same, s("5"), s("5")),
    ]);
}

#[test]
fn prompt_diff_reads_both_copies_and_gives_sizes_and_labelled_rows() {
    let data = std::env::temp_dir().join(format!("harness-prompt-diff-{}", std::process::id()));
    let captures = data.join(harness_core::proxy::PROMPT_CAPTURES);
    std::fs::create_dir_all(&captures).unwrap();
    let sources = [SourceText { name: "First message".into(), text: "hi".into() }];
    assert_eq!(prompt_diff(&data, "s1", &sources), None);
    std::fs::write(captures.join("s1.in.json"), BEFORE).unwrap();
    assert_eq!(prompt_diff(&data, "s1", &sources), None, "only one copy");
    std::fs::write(captures.join("s1.out.json"), AFTER).unwrap();
    let diff = prompt_diff(&data, "s1", &sources).unwrap();
    let (before, after) = (readable_text(BEFORE.as_bytes()), readable_text(AFTER.as_bytes()));
    assert_eq!((diff.before_characters, diff.after_characters), (before.chars().count(), after.chars().count()));
    let row = |text: &str| diff.rows.iter().find(|r| r.before.as_deref() == Some(text) || r.after.as_deref() == Some(text)).unwrap_or_else(|| panic!("{text} missing"));
    for (line, kind) in [("# Memory", RowKind::Cut), ("old notes", RowKind::Cut), ("# Tone", RowKind::Same), ("reminder", RowKind::Cut), ("Agent", RowKind::Cut), ("Bash", RowKind::Same)] {
        assert_eq!(row(line).kind, kind, "{line}");
    }
    assert_eq!(row("hi").source.as_deref(), Some("First message"));
    assert_eq!(row("# Tone").source.as_deref(), Some(CLAUDE_CODES_OWN));
    let web_search = r#"{"messages":[{"role":"user","content":"hi"}],"tools":[{"name":"web_search","type":"web_search_20250305"}]}"#;
    std::fs::write(captures.join("s3.in.json"), web_search).unwrap();
    std::fs::write(captures.join("s3.out.json"), web_search).unwrap();
    assert_eq!(prompt_diff(&data, "s3", &sources), None, "a web search is not the first prompt");
    std::fs::remove_dir_all(&data).unwrap();
}

#[test]
fn without_copies_the_reason_names_github_for_an_agent_that_ran_there() {
    assert!(no_copies_reason(true, None).starts_with("The proxy saved no copy of this session's first request"));
    assert!(no_copies_reason(true, Some(None)).contains("GitHub runner before Harness trimmed prompts there"));
    assert!(no_copies_reason(true, Some(Some(false))).contains("Trim prompts off"));
    assert!(no_copies_reason(true, Some(Some(true))).contains("could not start the proxy"));
    assert!(no_copies_reason(false, Some(Some(true))).contains("has not started a session"));
}

#[test]
fn an_agents_trim_setting_comes_from_its_run_or_is_unknown_once_that_is_gone() {
    let on_github = "Do it.\nWorker location: GitHub";
    assert_eq!(github_trim_setting(Some(&json!({ "trimPrompts": true })), on_github), Some(Some(true)));
    assert_eq!(github_trim_setting(Some(&json!({ "trimPrompts": false })), on_github), Some(Some(false)));
    assert_eq!(github_trim_setting(Some(&json!({})), on_github), Some(None));
    assert_eq!(github_trim_setting(None, on_github), Some(None));
    assert_eq!(github_trim_setting(None, "Do it."), None);
}

#[test]
fn a_run_of_changed_lines_pairs_up_until_one_side_runs_out() {
    let kinds = |old: &str, new: &str| diff_rows(old, new, &[]).into_iter().map(|r| r.kind).collect::<Vec<_>>();
    assert_eq!(kinds("a\nb\nz\n", "x\nz\n"), [RowKind::Changed, RowKind::Cut, RowKind::Same]);
    assert_eq!(kinds("a\nz\n", "x\ny\nz\n"), [RowKind::Changed, RowKind::Added, RowKind::Same]);
    assert_eq!(kinds("a\nz\n", "a\nnew\nz\n"), [RowKind::Same, RowKind::Added, RowKind::Same]);
}
