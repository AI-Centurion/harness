//! Runs /usr/bin/curl with a config on its standard input, so a request's token is never on a command line. Each
//! service writes its own config, reads the answer itself and has its own sentence for a failed exit.

use std::io::Write;
use std::process::{Command, Output, Stdio};

/// A value in curl's config syntax: in double quotes, with backslashes, quotes and line breaks escaped.
pub fn quote(s: &str) -> String {
    format!(
        "\"{}\"",
        s.replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('\n', "\\n")
            .replace('\r', "\\r")
    )
}

/// Runs /usr/bin/curl with `config` on its standard input; what it wrote out and how it exited.
pub fn run(config: &str) -> Result<Output, String> {
    run_program("/usr/bin/curl", config)
}

/// Runs `program` as curl. A config that could not be written all is an error only when the program exited
/// successfully; when it failed, its `Output` says so and the caller gives its own reason.
pub fn run_program(program: &str, config: &str) -> Result<Output, String> {
    let mut child = Command::new(program)
        .args(["--config", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Could not run curl: {e}"))?;
    let written = match child.stdin.take() {
        Some(mut stdin) => stdin.write_all(config.as_bytes()),
        None => Ok(()),
    };
    let out = child
        .wait_with_output()
        .map_err(|e| format!("Could not run curl: {e}"))?;
    match written {
        Err(e) if out.status.success() => Err(format!("Could not run curl: {e}")),
        _ => Ok(out),
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use super::*;

    /// A program run in place of curl: a shell script with `body`.
    fn fake_curl(body: &str) -> String {
        let dir = std::env::temp_dir().join(format!("harness-curl-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let script = dir.join("curl");
        std::fs::write(&script, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        script.display().to_string()
    }

    /// A config larger than a pipe's buffer, so writing it fails when the program does not read it.
    fn large_config() -> String {
        "x".repeat(1 << 20)
    }

    #[test]
    fn quote_escapes_backslashes_quotes_and_line_breaks() {
        assert_eq!(quote(r#"a\b"c"#), r#""a\\b\"c""#);
        assert_eq!(quote("a\nb\rc"), r#""a\nb\rc""#);
    }

    #[test]
    fn run_program_gives_what_the_program_wrote() {
        let out = run_program(&fake_curl("exec cat"), "url = \"x\"\n").unwrap();
        assert!(out.status.success());
        assert_eq!(out.stdout, b"url = \"x\"\n");
    }

    #[test]
    fn run_program_gives_the_output_of_a_failing_exit() {
        let out = run_program(&fake_curl("cat > /dev/null; echo 404; exit 6"), "url = \"x\"\n").unwrap();
        assert_eq!(out.status.code(), Some(6));
        assert_eq!(out.stdout, b"404\n");
    }

    #[test]
    fn run_program_reports_a_program_that_is_not_found() {
        let error = run_program("/no/such/curl", "secret").unwrap_err();
        assert!(error.starts_with("Could not run curl: "), "{error}");
        assert!(!error.contains("secret"));
    }

    #[test]
    fn run_program_reports_a_failed_write_when_the_program_exits_successfully() {
        let error = run_program(&fake_curl("exit 0"), &large_config()).unwrap_err();
        assert!(error.starts_with("Could not run curl: "), "{error}");
        assert!(!error.contains("xxx"));
    }

    #[test]
    fn run_program_gives_the_output_when_the_program_fails_before_reading() {
        let out = run_program(&fake_curl("exit 7"), &large_config()).unwrap();
        assert_eq!(out.status.code(), Some(7));
    }
}
