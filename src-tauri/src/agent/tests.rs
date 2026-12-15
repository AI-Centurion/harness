use super::*;

const INIT: &str = r#"{"type":"system","subtype":"init","session_id":"s1"}"#;
const ASSISTANT: &str = r#"{"type":"assistant","message":{"id":"msg_1","role":"assistant","model":"claude-3","content":[{"type":"text","text":"Done."}]},"session_id":"s1"}"#;
const RESULT: &str = r#"{"type":"result","subtype":"success","is_error":false,"duration_ms":100,"duration_api_ms":200,"num_turns":1,"session_id":"s1","total_cost_usd":0.01}"#;
const PERMISSION: &str = r#"{"type":"control_request","request_id":"r1","request":{"subtype":"can_use_tool","tool_name":"Bash","input":{"command":"rm -rf build"},"permission_suggestions":[],"tool_use_id":"toolu_1"}}"#;
const QUESTION: &str = r#"{"type":"control_request","request_id":"r2","request":{"subtype":"can_use_tool","tool_name":"AskUserQuestion","input":{"questions":[{"question":"Which colour?","header":"Colour","options":[{"label":"Red","description":""},{"label":"Blue","description":""}],"multiSelect":false},{"question":"Which sizes?","header":"Size","options":[{"label":"S","description":""},{"label":"M","description":""},{"label":"L","description":""}],"multiSelect":true}]},"permission_suggestions":[],"tool_use_id":"toolu_2"}}"#;
const NOTIFICATION: &str = r#"{"type":"system","subtype":"task_notification","task_id":"t1","status":"completed","output_file":"","summary":"Ran the build","uuid":"u1","session_id":"s1"}"#;

fn lines(ls: &[&str]) -> Vec<u8> {
    ls.iter().map(|l| format!("{l}\n")).collect::<String>().into_bytes()
}

fn answer(picks: &[u8], text: Option<&str>, multi: bool) -> crate::tmux::Answer {
    serde_json::from_value(json!({ "picks": picks, "text": text, "multi": multi })).unwrap()
}

#[test]
fn an_agent_starts_in_auto_mode_unless_settings_name_a_mode() {
    assert_eq!(args("--model opus"), format!("{FLAGS} --permission-mode auto --model opus"));
    assert_eq!(args("--model opus --permission-mode acceptEdits"), format!("{FLAGS} --model opus --permission-mode acceptEdits"));
}

#[test]
fn a_normal_turn_has_no_requests_and_reads_to_the_end() {
    let bytes = lines(&[INIT, ASSISTANT, RESULT]);
    let out = read(&bytes, 0, &HashSet::new());
    assert!(out.requests.is_empty());
    assert_eq!(out.offset, bytes.len() as u64);
    assert_eq!(out.messages.len(), 3);
    assert!(matches!(&out.messages[2], Message::Known(m) if m.as_result().is_some()));
}

#[test]
fn a_permission_request_stays_open_and_holds_the_offset() {
    let bytes = lines(&[INIT, ASSISTANT, PERMISSION]);
    let out = read(&bytes, 10, &HashSet::new());
    assert_eq!(out.requests, vec![Request { id: "r1".into(), tool: "Bash".into(), input: json!({"command": "rm -rf build"}) }]);
    assert_eq!(out.offset, 10 + lines(&[INIT, ASSISTANT]).len() as u64);
    // Answered: the next read moves past it.
    let out = read(&bytes, 10, &HashSet::from(["r1".to_string()]));
    assert!(out.requests.is_empty());
    assert_eq!(out.offset, 10 + bytes.len() as u64);
}

#[test]
fn a_withdrawn_request_is_not_open() {
    let bytes = lines(&[PERMISSION, r#"{"type":"control_cancel_request","request_id":"r1"}"#]);
    assert!(read(&bytes, 0, &HashSet::new()).requests.is_empty());
}

#[test]
fn a_permission_is_allowed_as_asked_or_denied() {
    let r = read(&lines(&[PERMISSION]), 0, &HashSet::new()).requests.remove(0);
    let yes = serde_json::to_value(answer_input(&r, &[answer(&[1], None, false)]).unwrap()).unwrap();
    assert_eq!(yes["type"], "control_response");
    assert_eq!(yes["response"]["subtype"], "success");
    assert_eq!(yes["response"]["request_id"], "r1");
    assert_eq!(yes["response"]["response"], json!({"behavior": "allow", "updatedInput": {"command": "rm -rf build"}}));
    let no = serde_json::to_value(answer_input(&r, &[answer(&[2], None, false)]).unwrap()).unwrap();
    assert_eq!(no["response"]["response"]["behavior"], "deny");
    let asked = asked(&r);
    assert!(asked.screen);
    assert_eq!(asked.questions[0].question, "Claude wants to use Bash: rm -rf build");
}

#[test]
fn a_question_is_answered_by_question_text_keeping_the_questions() {
    let r = read(&lines(&[ASSISTANT, QUESTION]), 0, &HashSet::new()).requests.remove(0);
    assert_eq!(asked(&r).questions.len(), 2);
    assert!(!asked(&r).screen);
    let v = serde_json::to_value(answer_input(&r, &[answer(&[3], Some("Green"), false), answer(&[1, 3], None, true)]).unwrap()).unwrap();
    let input = &v["response"]["response"]["updatedInput"];
    assert_eq!(v["response"]["response"]["behavior"], "allow");
    assert_eq!(input["answers"], json!({"Which colour?": "Green", "Which sizes?": "S, L"}));
    assert_eq!(input["questions"], r.input["questions"]);
    assert!(answer_input(&r, &[answer(&[1], None, false)]).is_err());
}

#[test]
fn the_page_shows_the_oldest_of_two_questions_asked_at_once() {
    // Claude can make two AskUserQuestion calls in one turn; the transcript shows the newest, but `answer` answers
    // the oldest, so the newest's answers were refused as one per question of the wrong request.
    let second = r#"{"type":"control_request","request_id":"r3","request":{"subtype":"can_use_tool","tool_name":"AskUserQuestion","input":{"questions":[{"question":"Which shape?","header":"Shape","options":[{"label":"Round","description":""}],"multiSelect":false}]},"permission_suggestions":[],"tool_use_id":"toolu_3"}}"#;
    let agent = data().join("agents/two-questions");
    std::fs::create_dir_all(&agent).unwrap();
    std::fs::write(agent.join("outbox.jsonl"), lines(&[ASSISTANT, QUESTION, ASSISTANT, second])).unwrap();
    let c = crate::db::open(":memory:").unwrap();
    let shown = waiting(&c, "json:two-questions").unwrap().unwrap();
    assert_eq!(shown.questions.iter().map(|q| q.question.as_str()).collect::<Vec<_>>(), ["Which colour?", "Which sizes?"]);
    let oldest = pending(&c, "json:two-questions").unwrap().remove(0);
    assert!(answer_input(&oldest, &[answer(&[1], None, false)]).is_err());
    assert!(answer_input(&oldest, &[answer(&[1], None, false), answer(&[2], None, true)]).is_ok());
    crate::db::agent_answered(&c, "json:two-questions", "r2").unwrap();
    assert_eq!(waiting(&c, "json:two-questions").unwrap().unwrap().questions[0].question, "Which shape?");
    crate::db::agent_answered(&c, "json:two-questions", "r3").unwrap();
    assert!(waiting(&c, "json:two-questions").unwrap().is_none());
}

#[test]
fn a_turn_nobody_asked_for_reads_like_any_other() {
    // A background task finishing starts a turn of its own: a second result with no message from Harness.
    let bytes = lines(&[INIT, ASSISTANT, RESULT, NOTIFICATION, ASSISTANT, RESULT]);
    let out = read(&bytes, 0, &HashSet::new());
    assert!(out.requests.is_empty());
    assert_eq!(out.offset, bytes.len() as u64);
    assert_eq!(out.messages.iter().filter(|m| matches!(m, Message::Known(m) if m.as_result().is_some())).count(), 2);
}

#[test]
fn an_unknown_type_is_kept_raw() {
    let out = read(&lines(&[r#"{"type":"brand_new","x":1}"#, RESULT]), 0, &HashSet::new());
    assert!(matches!(&out.messages[0], Message::Unknown(v) if *v == json!({"type": "brand_new", "x": 1})));
    assert!(matches!(&out.messages[1], Message::Known(_)));
}

#[test]
fn a_partial_last_line_waits_for_the_next_read() {
    let mut bytes = lines(&[INIT]);
    let whole = bytes.len() as u64;
    bytes.extend_from_slice(&PERMISSION.as_bytes()[..30]);
    let out = read(&bytes, 0, &HashSet::new());
    assert_eq!(out.offset, whole);
    assert!(out.requests.is_empty());
    assert_eq!(out.messages.len(), 1);
}

#[test]
fn tail_writes_the_accounts_usage_from_the_last_rate_limit_event() {
    let _ = data();
    let agent = data().join("agents/usage-event");
    std::fs::create_dir_all(&agent).unwrap();
    std::fs::write(agent.join("account"), "events\n").unwrap();
    let event = |used: f64, resets: u64| json!({"type": "rate_limit_event", "rate_limit_info": {"status": "allowed", "unifiedWindows": {
        "five_hour": {"utilization": used, "resetsAt": resets, "status": "allowed"},
        "seven_day": {"utilization": 0.64, "resetsAt": 4_000_000_000u64, "status": "allowed"}}}, "session_id": "s"}).to_string();
    let later = 3_999_999_999;
    std::fs::write(agent.join("outbox.jsonl"), lines(&[&event(0.05, later), RESULT, &event(0.12, later)])).unwrap();
    tail("json:usage-event");
    let usage = data().join("usage");
    assert_eq!(crate::usage::windows(&usage, "events"), vec![(12.0, later, "five-hour"), (64.0, 4_000_000_000, "weekly")]);
    // An event whose five-hour window has reset already leaves the file as it was.
    let mut f = std::fs::OpenOptions::new().append(true).open(agent.join("outbox.jsonl")).unwrap();
    f.write_all(&lines(&[&event(0.9, 1)])).unwrap();
    tail("json:usage-event");
    assert_eq!(crate::usage::windows(&usage, "events")[0], (12.0, later, "five-hour"));
    // One the crate cannot read is still recorded.
    let mut odd: Value = serde_json::from_str(&event(0.2, later)).unwrap();
    odd["session_id"] = json!(5);
    f.write_all(&lines(&[&odd.to_string()])).unwrap();
    tail("json:usage-event");
    assert_eq!(crate::usage::windows(&usage, "events")[0], (20.0, later, "five-hour"));
    assert_eq!(unknown("json:usage-event"), vec![odd]);
}

#[test]
fn tail_writes_no_usage_for_a_deepseek_agent() {
    let _ = data();
    let agent = data().join("agents/usage-deepseek");
    std::fs::create_dir_all(&agent).unwrap();
    std::fs::write(agent.join("account"), "deep").unwrap();
    std::fs::write(agent.join("kind"), "\"deepseek\"").unwrap();
    let event = json!({"type": "rate_limit_event", "rate_limit_info": {"unifiedWindows": {
        "five_hour": {"utilization": 0.5, "resetsAt": 3_999_999_999u64}}}}).to_string();
    std::fs::write(agent.join("outbox.jsonl"), lines(&[&event])).unwrap();
    tail("json:usage-deepseek");
    assert!(crate::usage::windows(&data().join("usage"), "deep").is_empty());
    // An agent started before the kind file was written is a Claude one.
    assert_eq!(kind("json:usage-events-none"), Kind::Claude);
}

/// The data folder every test in this process shares (ROOT is set once), with a fake `claude` first on PATH that
/// records, in the folder it runs in, its arguments (`args`), environment (`env`) and first stdin line (`stdin`),
/// writes `out` and `err`, stays up while `stay` exists, writes `done`, then ends its process group (the
/// real one leaves `tail` waiting for the next inbox line).
fn data() -> &'static Path {
    static DATA: OnceLock<PathBuf> = OnceLock::new();
    DATA.get_or_init(|| {
        let data = std::env::temp_dir().join(format!("harness-agent-tests-{}", std::process::id()));
        let bin = data.join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        let fake = bin.join("claude");
        std::fs::write(&fake, "#!/bin/sh\nprintf '%s\\n' \"$@\" > args\nenv > env\nhead -n 1 > stdin\necho out\necho err >&2\nwhile [ -e stay ]; do sleep 0.1; done\ntouch done\nkill -TERM 0\n").unwrap();
        Command::new("chmod").arg("755").arg(&fake).status().unwrap();
        std::env::set_var("PATH", format!("{}:{}", bin.display(), std::env::var("PATH").unwrap_or_default()));
        // Set in the app's own environment, so the agent's removing them shows.
        std::env::set_var("CLAUDE_CODE_OAUTH_TOKEN", "parent-token");
        std::env::set_var("TMUX_PANE", "%9");
        init(&data);
        data
    })
}

/// A fresh empty folder for an agent to run in.
fn folder(name: &str) -> PathBuf {
    let folder = data().join("folders").join(name);
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

fn wait_for(what: &str, ok: impl Fn() -> bool) {
    for _ in 0..100 {
        if ok() {
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!("timed out waiting for {what}");
}

fn read_to_string(path: impl AsRef<Path>) -> String {
    std::fs::read_to_string(path).unwrap()
}

#[test]
fn start_runs_claude_with_the_stream_json_flags_and_the_first_message_in_the_inbox() {
    let folder = folder("first");
    let handle = start("pin-first", &folder.to_string_lossy(), &Login::new("work", Kind::Claude, Some("tok-1")), "exec claude --model opus", Some("Hello")).unwrap();
    assert_eq!(handle, "json:pin-first");
    wait_for("claude to end", || folder.join("done").exists());
    stop(&handle).unwrap();
    let agent = data().join("agents/pin-first");
    let args: Vec<String> = read_to_string(folder.join("args")).lines().map(String::from).collect();
    let want: Vec<String> = format!("{FLAGS} --permission-mode auto --model opus").split(' ').map(String::from).collect();
    assert_eq!(args, want);
    let inbox = read_to_string(agent.join("inbox.jsonl"));
    let inbox: Vec<Value> = inbox.lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    assert_eq!(inbox.len(), 2);
    assert_eq!(inbox[0]["type"], "control_request");
    assert_eq!(inbox[0]["request"]["subtype"], "initialize");
    assert!(inbox[0]["request_id"].as_str().unwrap().starts_with("initialize-"));
    assert_eq!(inbox[1], serde_json::to_value(user_message("Hello", vec![])).unwrap());
    assert_eq!(serde_json::from_str::<Value>(&read_to_string(folder.join("stdin"))).unwrap(), inbox[0]);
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
    assert_eq!(env.get("CLAUDE_CODE_AUTO_COMPACT_WINDOW"), Some(&crate::tmux::AUTO_COMPACT_WINDOW));
    assert_eq!(env.get("CLAUDE_CODE_IDLE_COMPACT_MIN_TOKENS"), Some(&crate::tmux::IDLE_COMPACT_MIN_TOKENS));
}

#[test]
fn start_without_a_first_message_or_token_sends_only_initialize_and_drops_the_apps_token() {
    let folder = folder("bare");
    let agent = data().join("agents/pin-bare");
    std::fs::create_dir_all(&agent).unwrap();
    std::fs::write(agent.join("outbox.jsonl"), "old\n").unwrap();
    let handle = start("pin-bare", &folder.to_string_lossy(), &Login::main(), "claude --permission-mode plan", None).unwrap();
    wait_for("claude to end", || folder.join("done").exists());
    stop(&handle).unwrap();
    assert_eq!(read_to_string(folder.join("args")).lines().collect::<Vec<_>>().join(" "), format!("{FLAGS} --permission-mode plan"));
    assert_eq!(read_to_string(agent.join("inbox.jsonl")).lines().count(), 1);
    assert_eq!(read_to_string(agent.join("outbox.jsonl")), "old\nout\n");
    let env = read_to_string(folder.join("env"));
    assert!(!env.lines().any(|l| l.starts_with("CLAUDE_CODE_OAUTH_TOKEN=")), "{env}");
}

#[test]
fn start_on_deepseek_signs_in_to_deepseek_and_drops_the_apps_claude_variables() {
    let folder = folder("deepseek");
    std::env::set_var("ANTHROPIC_API_KEY", "parent-key");
    std::env::set_var("ANTHROPIC_MODEL", "parent-model");
    let handle = start("pin-deepseek", &folder.to_string_lossy(), &Login::new("ds", Kind::DeepSeek, Some("key-1")), "claude --model fable", None).unwrap();
    wait_for("claude to end", || folder.join("done").exists());
    stop(&handle).unwrap();
    let env = read_to_string(folder.join("env"));
    let env: HashMap<&str, &str> = env.lines().filter_map(|l| l.split_once('=')).collect();
    assert_eq!(env.get("HARNESS_ACCOUNT"), Some(&"ds"));
    assert_eq!(env.get("HARNESS_ACCOUNT_KIND"), Some(&"deepseek"));
    assert_eq!(env.get("ANTHROPIC_BASE_URL"), Some(&"https://api.deepseek.com/anthropic"));
    assert_eq!(env.get("ANTHROPIC_AUTH_TOKEN"), Some(&"key-1"));
    assert_eq!(env.get("ANTHROPIC_DEFAULT_FABLE_MODEL"), Some(&"deepseek-v4-pro"));
    assert_eq!(env.get("CLAUDE_CODE_SUBAGENT_MODEL"), Some(&"deepseek-flash"));
    for gone in ["CLAUDE_CODE_OAUTH_TOKEN", "ANTHROPIC_API_KEY", "ANTHROPIC_MODEL"] {
        assert_eq!(env.get(gone), None, "{gone}");
    }
    assert_eq!(env.get("CLAUDE_CODE_AUTO_COMPACT_WINDOW"), Some(&crate::tmux::AUTO_COMPACT_WINDOW));
    assert_eq!(read_to_string(data().join("agents/pin-deepseek/kind")), "\"deepseek\"");
}

#[test]
fn start_on_claude_drops_deepseek_variables_the_app_has() {
    let folder = folder("claude-after-deepseek");
    std::env::set_var("ANTHROPIC_BASE_URL", "https://elsewhere.invalid");
    let handle = start("pin-claude", &folder.to_string_lossy(), &Login::main(), "claude --model opus", None).unwrap();
    wait_for("claude to end", || folder.join("done").exists());
    stop(&handle).unwrap();
    let env = read_to_string(folder.join("env"));
    assert!(!env.lines().any(|l| l.starts_with("ANTHROPIC_BASE_URL=")), "{env}");
    assert_eq!(read_to_string(data().join("agents/pin-claude/kind")), "\"claude\"");
}

#[test]
fn start_refuses_an_agent_that_is_running_already() {
    let folder = folder("twice");
    std::fs::write(folder.join("stay"), "").unwrap();
    let handle = start("pin-twice", &folder.to_string_lossy(), &Login::main(), "claude --model opus", Some("one")).unwrap();
    wait_for("claude to start", || folder.join("stdin").exists());
    let inbox = read_to_string(data().join("agents/pin-twice/inbox.jsonl"));
    assert_eq!(start("pin-twice", &folder.to_string_lossy(), &Login::main(), "claude --model opus", Some("two")), Err("This agent is running already.".into()));
    assert_eq!(read_to_string(data().join("agents/pin-twice/inbox.jsonl")), inbox);
    stop(&handle).unwrap();
    assert!(!alive(&handle));
}

#[test]
fn start_refuses_a_name_that_is_not_a_plain_folder_name() {
    assert_eq!(start("../x", "/tmp", &Login::main(), "claude", None), Err("This is not an agent Harness runs.".into()));
}

#[test]
fn start_refuses_a_command_that_is_not_claude_after_writing_the_inbox() {
    let folder = folder("ls");
    assert_eq!(start("pin-ls", &folder.to_string_lossy(), &Login::main(), "exec ls -l", None), Err("The command does not start claude.".into()));
    assert_eq!(start("pin-ls", &folder.to_string_lossy(), &Login::main(), "claudette", None), Err("The command does not start claude.".into()));
    // A bare `claude`, with no arguments, is refused too.
    assert_eq!(start("pin-ls", &folder.to_string_lossy(), &Login::main(), "claude", None), Err("The command does not start claude.".into()));
    assert!(data().join("agents/pin-ls/inbox.jsonl").exists());
    assert!(!data().join("agents/pin-ls/pid").exists());
}

#[test]
fn start_reports_a_folder_that_does_not_exist() {
    let missing = data().join("folders/missing");
    assert_eq!(start("pin-missing", &missing.to_string_lossy(), &Login::main(), "claude --model opus", None), Err("Could not start claude: No such file or directory (os error 2)".into()));
    assert!(!data().join("agents/pin-missing/pid").exists());
}

#[test]
fn start_reports_each_file_it_cannot_write() {
    let agents = data().join("agents");
    std::fs::create_dir_all(&agents).unwrap();
    std::fs::write(agents.join("pin-file"), "").unwrap();
    assert_eq!(start("pin-file", "/tmp", &Login::main(), "claude", None), Err("File exists (os error 17)".into()));
    for (name, blocked) in [("pin-inbox", "inbox.jsonl"), ("pin-pid", "pid"), ("pin-account", "account")] {
        let folder = folder(name);
        std::fs::create_dir_all(agents.join(name).join(blocked)).unwrap();
        assert_eq!(start(name, &folder.to_string_lossy(), &Login::main(), "claude --model opus", None), Err("Is a directory (os error 21)".into()), "{blocked}");
        wait_for("claude to end", || blocked == "inbox.jsonl" || folder.join("done").exists());
    }
}

#[test]
fn only_plain_names_are_agents() {
    let agents = data().join("agents");
    assert_eq!(dir("json:queue-item-7").unwrap(), agents.join("queue-item-7"));
    for bad in ["json:../x", "json:", "json:a/b", "%3", "json:A"] {
        assert!(dir(bad).is_err(), "{bad}");
    }
}
