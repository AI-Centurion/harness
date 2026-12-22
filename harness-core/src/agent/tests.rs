use super::*;

mod outbox;
mod sent_messages;
mod session;
mod start;
mod tail;

const INIT: &str = r#"{"type":"system","subtype":"init","session_id":"s1"}"#;
const ASSISTANT: &str = r#"{"type":"assistant","message":{"id":"msg_1","role":"assistant","model":"claude-3","content":[{"type":"text","text":"Done."}]},"session_id":"s1"}"#;
const RESULT: &str = r#"{"type":"result","subtype":"success","is_error":false,"duration_ms":100,"duration_api_ms":200,"num_turns":1,"session_id":"s1","total_cost_usd":0.01}"#;
const PERMISSION: &str = r#"{"type":"control_request","request_id":"r1","request":{"subtype":"can_use_tool","tool_name":"Bash","input":{"command":"rm -rf build"},"permission_suggestions":[],"tool_use_id":"toolu_1"}}"#;
const QUESTION: &str = r#"{"type":"control_request","request_id":"r2","request":{"subtype":"can_use_tool","tool_name":"AskUserQuestion","input":{"questions":[{"question":"Which colour?","header":"Colour","options":[{"label":"Red","description":""},{"label":"Blue","description":""}],"multiSelect":false},{"question":"Which sizes?","header":"Size","options":[{"label":"S","description":""},{"label":"M","description":""},{"label":"L","description":""}],"multiSelect":true}]},"permission_suggestions":[],"tool_use_id":"toolu_2"}}"#;
const NOTIFICATION: &str = r#"{"type":"system","subtype":"task_notification","task_id":"t1","status":"completed","output_file":"","summary":"Ran the build","uuid":"u1","session_id":"s1"}"#;

fn lines(ls: &[&str]) -> Vec<u8> {
    ls.iter()
        .map(|l| format!("{l}\n"))
        .collect::<String>()
        .into_bytes()
}

fn answer(picks: &[u8], text: Option<&str>, multi: bool) -> crate::tmux::Answer {
    serde_json::from_value(json!({ "picks": picks, "text": text, "multi": multi })).unwrap()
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
        crate::db::open(data.join("harness.db")).unwrap();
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
fn only_plain_names_are_agents() {
    let agents = data().join("agents");
    assert_eq!(
        dir("json:queue-item-7").unwrap(),
        agents.join("queue-item-7")
    );
    for bad in ["json:../x", "json:", "json:a/b", "%3", "json:A"] {
        assert!(dir(bad).is_err(), "{bad}");
    }
}
