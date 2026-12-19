use super::*;

#[test]
fn a_worker_running_bash_has_its_description_as_intent() {
    let line =
        |content: Value| serde_json::json!({"type": "assistant", "message": {"content": content}});
    let lines = [line(
        serde_json::json!([{"type": "tool_use", "name": "Bash", "input": {"command": "git rebase origin/main", "description": "Rebase the branch"}}]),
    )];
    assert_eq!(intent_of(&lines, 80).as_deref(), Some("Rebase the branch"));
    assert_eq!(intent_of(&lines, 6).as_deref(), Some("Rebase…"));
}

#[test]
fn a_call_without_a_description_has_a_phrase_from_its_tool_and_argument() {
    let call = |name: &str, input: Value| {
        let lines = [
            serde_json::json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "name": name, "input": input}]}}),
        ];
        intent_of(&lines, 80)
    };
    assert_eq!(
        call("Read", serde_json::json!({"file_path": "/a/src/diff.tsx"})).as_deref(),
        Some("Reading diff.tsx")
    );
    assert_eq!(
        call(
            "Edit",
            serde_json::json!({"file_path": "/a/b.rs", "old_string": "x"})
        )
        .as_deref(),
        Some("Editing b.rs")
    );
    assert_eq!(
        call("Write", serde_json::json!({"file_path": "/a/notes.md"})).as_deref(),
        Some("Writing notes.md")
    );
    assert_eq!(
        call("Grep", serde_json::json!({"pattern": "fn intent_of"})).as_deref(),
        Some("Searching for fn intent_of")
    );
    assert_eq!(
        call(
            "Skill",
            serde_json::json!({"skill": "deklonk", "args": "src"})
        )
        .as_deref(),
        Some("Running /deklonk")
    );
    assert_eq!(
        call("Skill", serde_json::json!({})).as_deref(),
        Some("Running a skill")
    );
    assert_eq!(
        call(
            "Agent",
            serde_json::json!({"prompt": "Do it", "subagent_type": "coder"})
        )
        .as_deref(),
        Some("Starting an agent")
    );
    assert_eq!(
        call("mcp__harness__list_tasks", serde_json::json!({})).as_deref(),
        Some("Using list tasks")
    );
    // A Bash call by its program and subcommand, past a `cd` and `NAME=value` settings, never the whole command.
    let bash = |command: &str| call("Bash", serde_json::json!({"command": command}));
    assert_eq!(
        bash("cd /x && PATH=\"$HOME/.cargo/bin:$PATH\" cargo test --lib").as_deref(),
        Some("Running cargo test")
    );
    assert_eq!(
        bash("'/Applications/Harness.app/Contents/MacOS/harness' queue add /tmp/x").as_deref(),
        Some("Running harness queue")
    );
    assert_eq!(
        bash("python3 -I /tmp/sim.py a b").as_deref(),
        Some("Running python3")
    );
    assert_eq!(bash("").as_deref(), Some("Running a command"));
}

#[test]
fn the_newest_call_gives_the_intent_even_with_no_description() {
    let line =
        |content: Value| serde_json::json!({"type": "assistant", "message": {"content": content}});
    let lines = [
        line(
            serde_json::json!([{"type": "tool_use", "name": "Bash", "input": {"command": "git rebase origin/main", "description": "Rebase the branch"}}]),
        ),
        line(
            serde_json::json!([{"type": "tool_use", "name": "Read", "input": {"file_path": "/a/b.rs"}}]),
        ),
        // A sub-agent's call is not the worker's.
        serde_json::json!({"type": "assistant", "isSidechain": true, "message": {"content": [{"type": "tool_use", "name": "Bash", "input": {"command": "ls", "description": "List"}}]}}),
    ];
    assert_eq!(intent_of(&lines, 80).as_deref(), Some("Reading b.rs"));
}

#[test]
fn the_intent_is_found_behind_more_than_the_tail_of_other_records() {
    // Claude Code writes request records and attachments between calls; 300 KiB of them push the call out of the tail.
    let call = serde_json::json!({"type": "assistant", "message": {"content": [
        {"type": "tool_use", "name": "Bash", "input": {"command": "npm test", "description": "Run the tests"}}]}});
    let blob = serde_json::json!({"type": "api-request-blob", "blob": "x".repeat(30 * 1024)});
    let mut records = vec![call];
    records.extend(std::iter::repeat_n(blob, 10));
    let path = transcript("intent-behind-tail", &records);
    let intent = last_intent(&path, 80);
    std::fs::remove_file(&path).unwrap();
    assert_eq!(intent.as_deref(), Some("Run the tests"));
}

#[test]
fn a_transcript_not_written_yet_has_no_intent() {
    assert_eq!(
        last_intent(
            &std::env::temp_dir().join("harness-no-such-transcript.jsonl"),
            80
        ),
        None
    );
}

#[test]
fn call_phrase_names_each_tool_and_its_argument() {
    let phrase = |name: &str, input: Value| call_phrase(name, &input);
    assert_eq!(
        phrase("Bash", serde_json::json!({"command": "ls -la"})),
        "Running ls"
    );
    assert_eq!(phrase("Bash", serde_json::json!({})), "Running a command");
    assert_eq!(
        phrase(
            "Read",
            serde_json::json!({"file_path": "  /a/src/diff.tsx  "})
        ),
        "Reading diff.tsx"
    );
    assert_eq!(
        phrase("Read", serde_json::json!({"file_path": "/"})),
        "Reading a file"
    );
    assert_eq!(phrase("Read", serde_json::json!({})), "Reading a file");
    assert_eq!(
        phrase("Edit", serde_json::json!({"file_path": "/a/b.rs"})),
        "Editing b.rs"
    );
    assert_eq!(phrase("Edit", serde_json::json!({})), "Editing a file");
    assert_eq!(
        phrase("MultiEdit", serde_json::json!({"file_path": "/a/c.rs"})),
        "Editing c.rs"
    );
    assert_eq!(phrase("MultiEdit", serde_json::json!({})), "Editing a file");
    assert_eq!(
        phrase(
            "NotebookEdit",
            serde_json::json!({"notebook_path": "/n/x.ipynb", "file_path": "/n/y.rs"})
        ),
        "Editing x.ipynb"
    );
    assert_eq!(
        phrase("NotebookEdit", serde_json::json!({"file_path": "/n/y.rs"})),
        "Editing a notebook"
    );
    assert_eq!(
        phrase("Write", serde_json::json!({"file_path": "/a/notes.md"})),
        "Writing notes.md"
    );
    assert_eq!(phrase("Write", serde_json::json!({})), "Writing a file");
    assert_eq!(
        phrase("Grep", serde_json::json!({"pattern": "  fn main "})),
        "Searching for fn main"
    );
    assert_eq!(
        phrase("Grep", serde_json::json!({"pattern": "   "})),
        "Searching the code"
    );
    assert_eq!(
        phrase("Glob", serde_json::json!({"pattern": "**/*.rs"})),
        "Finding **/*.rs"
    );
    assert_eq!(phrase("Glob", serde_json::json!({})), "Finding files");
    assert_eq!(
        phrase("Skill", serde_json::json!({"skill": "/deklonk"})),
        "Running /deklonk"
    );
    assert_eq!(
        phrase("Skill", serde_json::json!({"skill": "clean-code"})),
        "Running /clean-code"
    );
    assert_eq!(
        phrase("Skill", serde_json::json!({"skill": " / "})),
        "Running a skill"
    );
    assert_eq!(
        phrase("Agent", serde_json::json!({"prompt": "x"})),
        "Starting an agent"
    );
    assert_eq!(phrase("Task", serde_json::json!({})), "Starting an agent");
    assert_eq!(
        phrase("WebSearch", serde_json::json!({"query": "rust llvm-cov"})),
        "Searching the web for rust llvm-cov"
    );
    assert_eq!(
        phrase("WebSearch", serde_json::json!({})),
        "Searching the web"
    );
    assert_eq!(
        phrase(
            "WebFetch",
            serde_json::json!({"url": "https://docs.rs/serde/latest"})
        ),
        "Reading docs.rs"
    );
    assert_eq!(
        phrase("WebFetch", serde_json::json!({"url": "docs.rs"})),
        "Reading a web page"
    );
    assert_eq!(
        phrase("WebFetch", serde_json::json!({})),
        "Reading a web page"
    );
    assert_eq!(
        phrase("AskUserQuestion", serde_json::json!({"questions": []})),
        "Asking a question"
    );
    assert_eq!(
        phrase("TodoWrite", serde_json::json!({})),
        "Updating its to-do list"
    );
    assert_eq!(
        phrase(
            "mcp__claude-artifacts__publish_files",
            serde_json::json!({})
        ),
        "Using publish files"
    );
    assert_eq!(
        phrase("Some_Tool", serde_json::json!({})),
        "Using Some Tool"
    );
    assert_eq!(phrase("", serde_json::json!({})), "Using ");
}
