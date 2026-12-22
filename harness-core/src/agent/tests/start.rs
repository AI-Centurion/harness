//! Starting an agent's `claude -p` process with a fake `claude`.

use super::*;

#[test]
fn start_runs_claude_with_the_stream_json_flags_and_the_first_message_in_the_inbox() {
    let folder = folder("first");
    let handle = start(
        "pin-first",
        &folder.to_string_lossy(),
        &Login::new("work", Kind::Claude, Some("tok-1")),
        "exec claude --model opus",
        Some("Hello"),
    )
    .unwrap();
    assert_eq!(handle, "json:pin-first");
    wait_for("claude to end", || folder.join("done").exists());
    stop(&handle).unwrap();
    let agent = data().join("agents/pin-first");
    let args: Vec<String> = read_to_string(folder.join("args"))
        .lines()
        .map(String::from)
        .collect();
    let want: Vec<String> = format!("{FLAGS} --permission-mode auto --model opus")
        .split(' ')
        .map(String::from)
        .collect();
    assert_eq!(args, want);
    let inbox = read_to_string(agent.join("inbox.jsonl"));
    let inbox: Vec<Value> = inbox
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(inbox.len(), 2);
    assert_eq!(inbox[0]["type"], "control_request");
    assert_eq!(inbox[0]["request"]["subtype"], "initialize");
    assert!(inbox[0]["request_id"]
        .as_str()
        .unwrap()
        .starts_with("initialize-"));
    assert_eq!(
        inbox[1],
        serde_json::to_value(user_message("Hello", vec![])).unwrap()
    );
    assert_eq!(
        serde_json::from_str::<Value>(&read_to_string(folder.join("stdin"))).unwrap(),
        inbox[0]
    );
    assert_eq!(read_to_string(agent.join("outbox.jsonl")), "out\n");
    assert_eq!(read_to_string(agent.join("stderr.log")), "err\n");
    assert!(read_to_string(agent.join("pid")).parse::<i32>().unwrap() > 1);
    assert_eq!(read_to_string(agent.join("account")), "work");
    assert_eq!(account(&handle).as_deref(), Some("work"));
    let env = read_to_string(folder.join("env"));
    let env: HashMap<&str, &str> = env.lines().filter_map(|l| l.split_once('=')).collect();
    assert_eq!(env.get("HARNESS_ACCOUNT"), Some(&"work"));
    assert_eq!(env.get("HARNESS_PANE"), Some(&"json:pin-first"));
    assert_eq!(env.get("TMUX_PANE"), None);
    assert_eq!(env.get("CLAUDE_CODE_OAUTH_TOKEN"), Some(&"tok-1"));
    assert_eq!(
        env.get("CLAUDE_CODE_AUTO_COMPACT_WINDOW"),
        Some(&crate::tmux::AUTO_COMPACT_WINDOW)
    );
    assert_eq!(
        env.get("CLAUDE_CODE_IDLE_COMPACT_MIN_TOKENS"),
        Some(&crate::tmux::IDLE_COMPACT_MIN_TOKENS)
    );
    assert_eq!(env.get("CLAUDE_CODE_DISABLE_AUTO_MEMORY"), Some(&"1"));
}

#[test]
fn start_without_a_first_message_or_token_sends_only_initialize_and_drops_the_apps_token() {
    let folder = folder("bare");
    let agent = data().join("agents/pin-bare");
    std::fs::create_dir_all(&agent).unwrap();
    std::fs::write(agent.join("outbox.jsonl"), "old\n").unwrap();
    let handle = start(
        "pin-bare",
        &folder.to_string_lossy(),
        &Login::main(),
        "claude --permission-mode plan",
        None,
    )
    .unwrap();
    wait_for("claude to end", || folder.join("done").exists());
    stop(&handle).unwrap();
    assert_eq!(
        read_to_string(folder.join("args"))
            .lines()
            .collect::<Vec<_>>()
            .join(" "),
        format!("{FLAGS} --permission-mode plan")
    );
    assert_eq!(read_to_string(agent.join("inbox.jsonl")).lines().count(), 1);
    assert_eq!(read_to_string(agent.join("outbox.jsonl")), "old\nout\n");
    let env = read_to_string(folder.join("env"));
    assert!(
        !env.lines()
            .any(|l| l.starts_with("CLAUDE_CODE_OAUTH_TOKEN=")),
        "{env}"
    );
}

#[test]
fn start_on_deepseek_signs_in_to_deepseek_and_drops_the_apps_claude_variables() {
    let folder = folder("deepseek");
    std::env::set_var("ANTHROPIC_API_KEY", "parent-key");
    std::env::set_var("ANTHROPIC_MODEL", "parent-model");
    let handle = start(
        "pin-deepseek",
        &folder.to_string_lossy(),
        &Login::new("ds", Kind::DeepSeek, Some("key-1")),
        "claude --model fable",
        None,
    )
    .unwrap();
    wait_for("claude to end", || folder.join("done").exists());
    stop(&handle).unwrap();
    let env = read_to_string(folder.join("env"));
    let env: HashMap<&str, &str> = env.lines().filter_map(|l| l.split_once('=')).collect();
    assert_eq!(env.get("HARNESS_ACCOUNT"), Some(&"ds"));
    assert_eq!(env.get("HARNESS_ACCOUNT_KIND"), Some(&"deepseek"));
    assert_eq!(
        env.get("ANTHROPIC_BASE_URL"),
        Some(&"https://api.deepseek.com/anthropic")
    );
    assert_eq!(env.get("ANTHROPIC_AUTH_TOKEN"), Some(&"key-1"));
    assert_eq!(
        env.get("ANTHROPIC_DEFAULT_FABLE_MODEL"),
        Some(&"deepseek-v4-pro")
    );
    assert_eq!(
        env.get("CLAUDE_CODE_SUBAGENT_MODEL"),
        Some(&"deepseek-flash")
    );
    for gone in [
        "CLAUDE_CODE_OAUTH_TOKEN",
        "ANTHROPIC_API_KEY",
        "ANTHROPIC_MODEL",
    ] {
        assert_eq!(env.get(gone), None, "{gone}");
    }
    assert_eq!(
        env.get("CLAUDE_CODE_AUTO_COMPACT_WINDOW"),
        Some(&crate::tmux::AUTO_COMPACT_WINDOW)
    );
    assert_eq!(
        read_to_string(data().join("agents/pin-deepseek/kind")),
        "\"deepseek\""
    );
}

#[test]
fn start_on_claude_drops_deepseek_variables_the_app_has() {
    let folder = folder("claude-after-deepseek");
    std::env::set_var("ANTHROPIC_BASE_URL", "https://elsewhere.invalid");
    let handle = start(
        "pin-claude",
        &folder.to_string_lossy(),
        &Login::main(),
        "claude --model opus",
        None,
    )
    .unwrap();
    wait_for("claude to end", || folder.join("done").exists());
    stop(&handle).unwrap();
    let env = read_to_string(folder.join("env"));
    assert!(
        !env.lines().any(|l| l.starts_with("ANTHROPIC_BASE_URL=")),
        "{env}"
    );
    assert_eq!(
        read_to_string(data().join("agents/pin-claude/kind")),
        "\"claude\""
    );
}

#[test]
fn start_refuses_an_agent_that_is_running_already() {
    let folder = folder("twice");
    std::fs::write(folder.join("stay"), "").unwrap();
    let handle = start(
        "pin-twice",
        &folder.to_string_lossy(),
        &Login::main(),
        "claude --model opus",
        Some("one"),
    )
    .unwrap();
    wait_for("claude to start", || folder.join("stdin").exists());
    let inbox = read_to_string(data().join("agents/pin-twice/inbox.jsonl"));
    assert_eq!(
        start(
            "pin-twice",
            &folder.to_string_lossy(),
            &Login::main(),
            "claude --model opus",
            Some("two")
        ),
        Err("This agent is running already.".into())
    );
    assert_eq!(
        read_to_string(data().join("agents/pin-twice/inbox.jsonl")),
        inbox
    );
    stop(&handle).unwrap();
    assert!(!alive(&handle));
}

#[test]
fn start_refuses_a_name_that_is_not_a_plain_folder_name() {
    assert_eq!(
        start("../x", "/tmp", &Login::main(), "claude", None),
        Err("This is not an agent Harness runs.".into())
    );
}

#[test]
fn start_refuses_a_command_that_is_not_claude_after_writing_the_inbox() {
    let folder = folder("ls");
    assert_eq!(
        start(
            "pin-ls",
            &folder.to_string_lossy(),
            &Login::main(),
            "exec ls -l",
            None
        ),
        Err("The command does not start claude.".into())
    );
    assert_eq!(
        start(
            "pin-ls",
            &folder.to_string_lossy(),
            &Login::main(),
            "claudette",
            None
        ),
        Err("The command does not start claude.".into())
    );
    // A bare `claude`, with no arguments, is refused too.
    assert_eq!(
        start(
            "pin-ls",
            &folder.to_string_lossy(),
            &Login::main(),
            "claude",
            None
        ),
        Err("The command does not start claude.".into())
    );
    assert!(data().join("agents/pin-ls/inbox.jsonl").exists());
    assert!(!data().join("agents/pin-ls/pid").exists());
}

#[test]
fn start_reports_a_folder_that_does_not_exist() {
    let missing = data().join("folders/missing");
    assert_eq!(
        start(
            "pin-missing",
            &missing.to_string_lossy(),
            &Login::main(),
            "claude --model opus",
            None
        ),
        Err("Could not start claude: No such file or directory (os error 2)".into())
    );
    assert!(!data().join("agents/pin-missing/pid").exists());
}

#[test]
fn start_reports_each_file_it_cannot_write() {
    let agents = data().join("agents");
    std::fs::create_dir_all(&agents).unwrap();
    std::fs::write(agents.join("pin-file"), "").unwrap();
    assert_eq!(
        start("pin-file", "/tmp", &Login::main(), "claude", None),
        Err("File exists (os error 17)".into())
    );
    for (name, blocked) in [
        ("pin-inbox", "inbox.jsonl"),
        ("pin-pid", "pid"),
        ("pin-account", "account"),
    ] {
        let folder = folder(name);
        std::fs::create_dir_all(agents.join(name).join(blocked)).unwrap();
        assert_eq!(
            start(
                name,
                &folder.to_string_lossy(),
                &Login::main(),
                "claude --model opus",
                None
            ),
            Err("Is a directory (os error 21)".into()),
            "{blocked}"
        );
        wait_for("claude to end", || {
            blocked == "inbox.jsonl" || folder.join("done").exists()
        });
    }
}

#[test]
fn an_agent_starts_in_auto_mode_unless_settings_name_a_mode() {
    assert_eq!(
        args("--model opus"),
        format!("{FLAGS} --permission-mode auto --model opus")
    );
    assert_eq!(
        args("--model opus --permission-mode acceptEdits"),
        format!("{FLAGS} --model opus --permission-mode acceptEdits")
    );
}

#[test]
fn an_agent_starts_with_the_agents_path() {
    let process = prepare_claude_process(
        "true",
        "/",
        &Login::new("work", Kind::Claude, Some("tok")),
        "json:x",
    );
    let path = process
        .get_envs()
        .find(|(k, _)| *k == "PATH")
        .and_then(|(_, v)| v)
        .map(|v| v.to_string_lossy().into_owned());
    assert_eq!(path, Some(crate::search_path::for_agents()));
}
