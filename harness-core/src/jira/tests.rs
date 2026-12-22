//! Jira's requests against a fake curl, and its documents.

mod document;
mod filters;
mod issues;
mod sign_in;
mod transitions;

use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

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
    std::fs::write(&script, format!("#!/bin/sh\ncat >> '{d}/requests'\nn=$(cat '{d}/count' 2>/dev/null || echo 0)\necho $((n+1)) > '{d}/count'\necho \"$@\" >> '{d}/arguments'\nexec cat '{d}/answer-'$n\n")).unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    request::FAKE_CURL.with(|f| *f.borrow_mut() = Some(script.display().to_string()));
    log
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
