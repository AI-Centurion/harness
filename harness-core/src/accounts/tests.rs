use super::*;

mod add_remove;
mod order;
mod login;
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
    std::fs::write(&script, format!("#!/bin/sh\necho \"$@\" > '{}'\ncat >> '{}'\nexit {code}\n", log.display(), log.display())).unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    FAKE_SECURITY.with(|f| *f.borrow_mut() = Some(script.display().to_string()));
    log
}

fn missing_security() {
    FAKE_SECURITY.with(|f| *f.borrow_mut() = Some("/nonexistent/security".into()));
}

/// A usage folder of its own for test `name`, where `used` records each account's five-hour window as that percent used.
fn usage_at(name: &str, used: &[(&str, f64)]) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("harness-thresholds-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let later = crate::usage::now() + 1000;
    for (account, percent) in used {
        crate::usage::record(&dir, account, Some(serde_json::json!({"used_percentage": percent, "resets_at": later})), None);
    }
    dir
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
