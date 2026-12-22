use super::*;

mod add_remove;
mod backup_key;
mod jira_token;
mod login;
mod order;
mod secrets;

/// A made-up DeepSeek key, built at run time so secret scanners do not take it for a real one.
fn fake_key() -> String {
    format!("sk-{}", "0123456789abcdef".repeat(2))
}

/// Makes `security` a script, for this test's thread, that writes its arguments and stdin to the file returned and
/// exits with `code`.
fn fake_security(code: i32) -> std::path::PathBuf {
    use std::os::unix::fs::PermissionsExt;
    static RUN: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = RUN.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("harness-security-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let log = dir.join("log");
    let script = dir.join("security");
    let body = format!(
        "echo \"$@\" > '{}'\ncat >> '{}'\nexit {code}\n",
        log.display(),
        log.display()
    );
    std::fs::write(
        &script,
        format!("#!/bin/sh\n[ \"$1\" = --probe ] && exit 0\n{body}"),
    )
    .unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    wait_until_runnable(&script);
    FAKE_SECURITY.with(|f| *f.borrow_mut() = Some(script.display().to_string()));
    log
}

/// Waits until `script` can be run. A child another test thread forks while the script is being written holds the
/// script open for writing until that child runs its own program, and Linux refuses to run a file open for writing
/// ("Text file busy").
fn wait_until_runnable(script: &std::path::Path) {
    for _ in 0..100 {
        match std::process::Command::new(script).arg("--probe").status() {
            Err(e) if e.raw_os_error() == Some(26) => {
                std::thread::sleep(std::time::Duration::from_millis(10))
            }
            _ => return,
        }
    }
}

fn missing_security() {
    FAKE_SECURITY.with(|f| *f.borrow_mut() = Some("/nonexistent/security".into()));
}

/// Replaces every account's usage in `c` by `used`: each account's five-hour window at that percent used.
fn usage_at(c: &Connection, used: &[(&str, f64)]) {
    c.execute("DELETE FROM account_usage", []).unwrap();
    let later = crate::usage::now() + 1000;
    for (account, percent) in used {
        let five = crate::usage::Window {
            percent: Some(*percent),
            resets: Some(later),
        };
        crate::usage::record(c, account, five, crate::usage::Window::default(), 1).unwrap();
    }
}

/// A database with saved accounts `a` (Claude, saved before kinds were) and `ds` (DeepSeek).
fn with_deepseek() -> Connection {
    let c = db::open(":memory:").unwrap();
    save_names(&c, &["a".into(), "ds".into()]).unwrap();
    set_kind(&c, "ds", Some(Kind::DeepSeek)).unwrap();
    c
}

const DEEPSEEK_UNSET: [&str; 8] = [
    "ANTHROPIC_BASE_URL",
    "ANTHROPIC_AUTH_TOKEN",
    "ANTHROPIC_DEFAULT_FABLE_MODEL",
    "ANTHROPIC_DEFAULT_OPUS_MODEL",
    "ANTHROPIC_DEFAULT_SONNET_MODEL",
    "ANTHROPIC_DEFAULT_HAIKU_MODEL",
    "CLAUDE_CODE_SUBAGENT_MODEL",
    "HARNESS_ACCOUNT_KIND",
];
