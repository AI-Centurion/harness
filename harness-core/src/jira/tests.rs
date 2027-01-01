//! Jira's requests against a fake curl, and its documents.

mod document;
mod filters;
mod involved;
mod issues;
mod sign_in;
mod transitions;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use super::*;

/// Answers each request in turn with `(status, body)`, and returns the file its configs are written to.
fn fake_curl(answers: &[(u16, &str)]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("harness-jira-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    for (i, (status, body)) in answers.iter().enumerate() {
        std::fs::write(dir.join(format!("answer-{i}")), format!("{body}\n{status}")).unwrap();
    }
    let script = dir.join("curl");
    let log = dir.join("requests");
    let d = dir.display();
    write_program(&script, &format!("#!/bin/sh\ncat >> '{d}/requests'\nn=$(cat '{d}/count' 2>/dev/null || echo 0)\necho $((n+1)) > '{d}/count'\necho \"$@\" >> '{d}/arguments'\nexec cat '{d}/answer-'$n\n"));
    request::FAKE_CURL.with(|f| *f.borrow_mut() = Some(script.display().to_string()));
    log
}

/// Writes `text` to `program` and makes it runnable, all in a child process. If this process had the file open for
/// writing, a child another test thread forks meanwhile would hold it open too, and Linux refuses to run a file open for
/// writing ("Text file busy").
fn write_program(program: &Path, text: &str) {
    let mut writer = Command::new("/bin/sh")
        .args(["-c", "cat > \"$1\" && chmod 755 \"$1\"", "sh"])
        .arg(program)
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    writer.stdin.take().unwrap().write_all(text.as_bytes()).unwrap();
    assert!(writer.wait().unwrap().success());
}

fn login() -> Login {
    let site = "https://acme.atlassian.net".to_string();
    Login {
        account: Account {
            api: site.clone(),
            site,
            email: "ada@acme.test".into(),
            name: "Ada".into(),
        },
        token: "secret-token".into(),
    }
}
