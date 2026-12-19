//! Starting cloud sessions and DeepSeek workers.

use super::*;

#[test]
fn start_worker_on_deepseek_sets_deepseeks_variables_and_removes_claudes() {
    let log = fake(|line| {
        if line.starts_with("display-message") {
            printed("%41\n")
        } else {
            printed("/bin/zsh\n")
        }
    });
    let dir = folder("worker-deepseek", "p");
    let login = Login::new("ds", Kind::DeepSeek, Some("key-1"));
    assert_eq!(
        start_worker(
            "queue-item-7",
            dir.to_str().unwrap(),
            &login,
            "exec claude --model fable"
        ),
        Ok("%41".into())
    );
    let calls = calls(&log);
    let session = "harness-dev-queue-item-7";
    let (set, unset) = (
        format!("set-environment -t '={session}'"),
        format!("set-environment -r -t '={session}'"),
    );
    assert_eq!(
        calls[2],
        format!(
            "source-file - {set} HARNESS_ACCOUNT 'ds'\n{set} CLAUDE_CODE_AUTO_COMPACT_WINDOW 150000\n{set} CLAUDE_CODE_IDLE_COMPACT_MIN_TOKENS 100000\n{set} CLAUDE_CODE_DISABLE_AUTO_MEMORY 1\n\
             {set} ANTHROPIC_BASE_URL 'https://api.deepseek.com/anthropic'\n{set} ANTHROPIC_AUTH_TOKEN 'key-1'\n\
             {set} ANTHROPIC_DEFAULT_FABLE_MODEL 'deepseek-v4-pro'\n{set} ANTHROPIC_DEFAULT_OPUS_MODEL 'deepseek-v4-pro'\n\
             {set} ANTHROPIC_DEFAULT_SONNET_MODEL 'deepseek-flash'\n{set} ANTHROPIC_DEFAULT_HAIKU_MODEL 'deepseek-flash'\n\
             {set} CLAUDE_CODE_SUBAGENT_MODEL 'deepseek-flash'\n{set} HARNESS_ACCOUNT_KIND 'deepseek'\n\
             {unset} CLAUDE_CODE_OAUTH_TOKEN\n{unset} ANTHROPIC_API_KEY\n{unset} ANTHROPIC_MODEL\n"
        )
    );
    // The key is only on tmux's stdin, never on a command line.
    assert!(
        calls
            .iter()
            .filter(|c| !c.starts_with("source-file"))
            .all(|c| !c.contains("key-1")),
        "{calls:?}"
    );
}

#[test]
fn start_cloud_refuses_empty_text_and_an_option() {
    let log = cloud_tmux(|| printed(""));
    let dir = folder("cloud-refuse", "p");
    let dir = dir.to_str().unwrap();
    assert_eq!(
        start_cloud(dir, " \n ", &Login::main()),
        Err("Paste a cloud session's address, or type a task to start a new one.".into())
    );
    assert_eq!(
        start_cloud(dir, " -h", &Login::main()),
        Err("The text cannot start with \"-\".".into())
    );
    assert_eq!(
        start_cloud("/no/such/harness/folder", "task", &Login::main()),
        Err("This folder no longer exists.".into())
    );
    assert!(calls(&log).is_empty());
}

#[test]
fn start_cloud_starts_a_new_cloud_session_on_a_task() {
    let log = cloud_tmux(|| printed(""));
    let dir = folder("cloud-task", "my.proj:1");
    let path = dir.to_str().unwrap();
    assert_eq!(
        start_cloud(
            path,
            "  fix it's bug  ",
            &Login::new("work", Kind::Claude, Some("tok"))
        ),
        Ok("harness-dev-cloud-my-proj-1".into())
    );
    let set = "set-environment -t '=harness-dev-cloud-my-proj-1'";
    assert_eq!(
        calls(&log),
        [
            format!("new-session -d -s harness-dev-cloud-my-proj-1 -c {path}"),
            SHELL.to_string(),
            format!(
                "source-file - {set} HARNESS_ACCOUNT 'work'\n{set} CLAUDE_CODE_AUTO_COMPACT_WINDOW 150000\n{set} CLAUDE_CODE_IDLE_COMPACT_MIN_TOKENS 100000\n{set} CLAUDE_CODE_DISABLE_AUTO_MEMORY 1\n{set} CLAUDE_CODE_OAUTH_TOKEN 'tok'\n{}",
                no_deepseek("harness-dev-cloud-my-proj-1")
            ),
            "respawn-pane -k -t =harness-dev-cloud-my-proj-1: /bin/zsh -l -i -c claude --cloud 'fix it'\\''s bug'; exec '/bin/zsh' -l".to_string(),
        ]
    );
}

#[test]
fn start_cloud_teleports_to_an_existing_cloud_session() {
    let log = cloud_tmux(|| printed(""));
    let dir = folder("cloud-teleport", "p");
    let path = dir.to_str().unwrap();
    assert_eq!(
        start_cloud(
            path,
            "https://claude.ai/code/session_ab12?x=1",
            &Login::main()
        ),
        Ok("harness-dev-cloud-p".into())
    );
    let calls = calls(&log);
    let unset = format!(
        "set-environment -r -t '=harness-dev-cloud-p' CLAUDE_CODE_OAUTH_TOKEN\n{}",
        no_deepseek("harness-dev-cloud-p")
    );
    assert!(calls[2].ends_with(&unset), "{}", calls[2]);
    assert_eq!(calls[3], "respawn-pane -k -t =harness-dev-cloud-p: /bin/zsh -l -i -c claude --teleport 'session_ab12'; exec '/bin/zsh' -l");
}

#[test]
fn start_cloud_numbers_the_name_when_it_is_taken() {
    let mut taken = 2;
    let log = cloud_tmux(move || {
        taken -= 1;
        if taken >= 0 {
            ran(1, "", "duplicate session: x")
        } else {
            printed("")
        }
    });
    let dir = folder("cloud-taken", "p");
    let path = dir.to_str().unwrap();
    assert_eq!(
        start_cloud(path, "task", &Login::main()),
        Ok("harness-dev-cloud-p-3".into())
    );
    let news: Vec<String> = calls(&log)
        .into_iter()
        .filter(|c| c.starts_with("new-session"))
        .collect();
    assert_eq!(
        news,
        [1, 2, 3].map(|i| format!(
            "new-session -d -s harness-dev-cloud-p{} -c {path}",
            if i == 1 {
                String::new()
            } else {
                format!("-{i}")
            }
        ))
    );
}

#[test]
fn start_cloud_gives_up_after_99_taken_names() {
    let log = cloud_tmux(|| ran(1, "", "duplicate session: x"));
    let dir = folder("cloud-full", "p");
    assert_eq!(
        start_cloud(dir.to_str().unwrap(), "task", &Login::main()),
        Err(
            "tmux sessions harness-dev-cloud-p to harness-dev-cloud-p-99 all exist already.".into()
        )
    );
    assert_eq!(calls(&log).len(), 99);
    assert!(calls(&log)[98].starts_with("new-session -d -s harness-dev-cloud-p-99 "));
}

#[test]
fn start_cloud_reports_tmux_refusing_a_new_session() {
    let dir = folder("cloud-refused", "p");
    let path = dir.to_str().unwrap();
    let log = cloud_tmux(|| ran(1, "", "  server exited  \nmore"));
    assert_eq!(
        start_cloud(path, "task", &Login::main()),
        Err("server exited".into())
    );
    assert_eq!(calls(&log).len(), 1);
    cloud_tmux(|| ran(1, "", ""));
    assert_eq!(
        start_cloud(path, "task", &Login::main()),
        Err("tmux could not start a session.".into())
    );
    cloud_tmux(|| Err("`tmux` is not installed or not on the app's PATH.".into()));
    assert_eq!(
        start_cloud(path, "task", &Login::main()),
        Err("`tmux` is not installed or not on the app's PATH.".into())
    );
}

#[test]
fn start_cloud_ends_the_session_when_the_account_cannot_be_set() {
    let log = fake(|line| {
        if line.starts_with("source-file") {
            ran(1, "", "")
        } else {
            printed("")
        }
    });
    let dir = folder("cloud-account", "p");
    assert_eq!(
        start_cloud(dir.to_str().unwrap(), "task", &Login::main()),
        Err("Could not give the session the account: tmux refused the command.".into())
    );
    let calls = calls(&log);
    assert_eq!(calls.len(), 4);
    assert_eq!(calls[3], "kill-session -t =harness-dev-cloud-p");
}

#[test]
fn start_cloud_ends_the_session_when_the_command_cannot_start() {
    let log = fake(|line| {
        if line.starts_with("respawn-pane") {
            ran(1, "", "bad shell")
        } else {
            printed("")
        }
    });
    let dir = folder("cloud-respawn", "p");
    assert_eq!(
        start_cloud(dir.to_str().unwrap(), "task", &Login::main()),
        Err("bad shell".into())
    );
    let calls = calls(&log);
    // tmux printed no default shell, so /bin/sh runs the command.
    assert!(
        calls[3].starts_with("respawn-pane -k -t =harness-dev-cloud-p: /bin/sh -l -i -c "),
        "{}",
        calls[3]
    );
    assert_eq!(calls[4..], ["kill-session -t =harness-dev-cloud-p"]);
}

// assistant
