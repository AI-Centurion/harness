//! A worker's prompt sections and first message.

use super::*;

#[test]
fn prompt_sections_lists_the_sources_in_the_order_claude_code_reads_them() {
    let root = std::env::temp_dir().join(format!("harness-raw-prompt-{}", std::process::id()));
    let (home, data, folder) = (root.join("home"), root.join("data"), root.join("work/repo"));
    for d in [home.join(".claude/rules"), data.clone(), folder.join(".claude")] {
        std::fs::create_dir_all(&d).unwrap();
    }
    let f = folder.to_string_lossy().into_owned();
    let records = super::sessions::records_dir(&home.join(".claude"), &f);
    std::fs::create_dir_all(records.join("memory")).unwrap();
    for (p, t) in [
        (data.join("launch-7.sh"), "exec claude --session-id s"),
        (data.join("worker-rules-7.md"), "rules"),
        (data.join("agents.json"), r#"{"coder":{"prompt":"persona"}}"#),
        (home.join(".claude/CLAUDE.md"), "global"),
        (home.join(".claude/rules/b.md"), "rule b"),
        (home.join(".claude/rules/a.md"), "rule a"),
        (root.join("work/CLAUDE.md"), "parent"),
        (folder.join("CLAUDE.md"), "project"),
        (records.join("memory/MEMORY.md"), "memory"),
        (records.join("s.jsonl"), "{\"type\":\"user\",\"message\":{\"content\":[{\"type\":\"text\",\"text\":\"first\"}]}}\n"),
    ] {
        std::fs::write(p, t).unwrap();
    }
    let out = prompt_sections(&home, &data, 7, Some("coder"), &f, Some("s"));
    let _ = std::fs::remove_dir_all(&root);
    let at = |t: &str| out.find(&format!("\n\n{t}\n")).unwrap_or_else(|| panic!("{t} missing from {out}"));
    let order = ["exec claude --session-id s", "rules", "persona", "global", "rule a", "rule b", "parent", "project", "memory", "first"].map(at);
    assert!(order.windows(2).all(|w| w[0] < w[1]), "{out}");
    assert!(out.starts_with("===== Command line: "));
}

#[test]
fn first_message_takes_a_plain_or_a_block_message() {
    assert_eq!(first_message("{\"type\":\"summary\"}\n{\"type\":\"user\",\"message\":{\"content\":\"hi\"}}").as_deref(), Some("hi"));
    assert_eq!(first_message("{\"type\":\"assistant\"}"), None);
}

#[test]
fn the_launch_command_is_saved_for_the_raw_prompt_tab() {
    let data = std::env::temp_dir().join(format!("harness-save-launch-{}", std::process::id()));
    assert!(save_launch(&data, 7, "exec claude").unwrap_err().starts_with("Could not save the launch command"));
    std::fs::create_dir_all(&data).unwrap();
    save_launch(&data, 7, "exec claude").unwrap();
    assert_eq!(std::fs::read_to_string(data.join("launch-7.sh")).unwrap(), "exec claude\n");
    std::fs::remove_dir_all(&data).unwrap();
}
