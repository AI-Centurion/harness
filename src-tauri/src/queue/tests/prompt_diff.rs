//! The Raw prompt tab's markdown diff of a session's first request, and its note when the proxy saved none.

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
    assert_eq!(readable_text(b"not json"), "not json");
}

#[test]
fn the_diff_marks_cut_and_added_lines_keeps_some_context_and_breaks_between_hunks() {
    let old: String = (1..=20).map(|n| format!("{n}\n")).collect();
    let new = old.replacen("2\n", "two\n", 1).replace("18\n", "");
    let lines = diff_lines(&old, &new);
    assert_eq!(lines, [" 1", "-2", "+two", " 3", " 4", " 5", "…", " 15", " 16", " 17", "-18", " 19", " 20"]);
    assert!(diff_lines("same\n", "same\n").is_empty());
}

#[test]
fn a_fence_outlasts_the_backticks_inside_it() {
    assert_eq!(fenced("diff", &["+a".into()]), "```diff\n+a\n```\n");
    assert_eq!(fenced("text", &["````x".into()]), "`````text\n````x\n`````\n");
}

#[test]
fn prompt_diff_reads_both_copies_and_gives_sizes_and_a_diff_block() {
    let data = std::env::temp_dir().join(format!("harness-prompt-diff-{}", std::process::id()));
    let captures = data.join(harness_core::proxy::PROMPT_CAPTURES);
    std::fs::create_dir_all(&captures).unwrap();
    assert_eq!(prompt_diff(&data, "s1"), None);
    std::fs::write(captures.join("s1.in.json"), BEFORE).unwrap();
    assert_eq!(prompt_diff(&data, "s1"), None, "only one copy");
    std::fs::write(captures.join("s1.out.json"), AFTER).unwrap();
    let md = prompt_diff(&data, "s1").unwrap();
    let sizes = format!("Before: {} bytes · After: {} bytes · Cut: {} bytes", BEFORE.len(), AFTER.len(), BEFORE.len() - AFTER.len());
    assert!(md.starts_with(&format!("## First request, before and after trimming\n\n{sizes}\n\n```diff\n")), "{md}");
    for line in ["-# Memory", "-old notes", " # Tone", "-reminder", "-Agent", " Bash"] {
        assert!(md.lines().any(|l| l == line), "{line} missing from {md}");
    }
    std::fs::write(captures.join("s2.in.json"), AFTER).unwrap();
    std::fs::write(captures.join("s2.out.json"), AFTER).unwrap();
    assert!(prompt_diff(&data, "s2").unwrap().ends_with("Trimming changed nothing in this request.\n"));
    let web_search = r#"{"messages":[{"role":"user","content":"hi"}],"tools":[{"name":"web_search","type":"web_search_20250305"}]}"#;
    std::fs::write(captures.join("s3.in.json"), web_search).unwrap();
    std::fs::write(captures.join("s3.out.json"), web_search).unwrap();
    assert_eq!(prompt_diff(&data, "s3"), None, "a web search is not the first prompt");
    std::fs::remove_dir_all(&data).unwrap();
}

#[test]
fn without_a_copy_the_rebuilt_sections_come_fenced_under_a_note() {
    let md = uncaptured("===== a =====\n\nbody\n");
    assert!(md.starts_with("The proxy saved no copy of this session's first request"), "{md}");
    assert!(md.ends_with("```text\n===== a =====\n\nbody\n```\n"), "{md}");
}
