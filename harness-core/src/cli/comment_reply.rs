//! `harness comment reply <reply id> "<text>" [--resolve]`, run by a queue worker: replies to a comment on its pull
//! request, marked so Harness does not take the reply for a new comment (github-runner/comment-reply.sh).

use std::process::{Command, Stdio};

/// What posts the reply, shared with the GitHub runners, which have no Harness.
const COMMENT_REPLY: &str = include_str!("../../../github-runner/comment-reply.sh");

pub fn comment_reply(args: &[String]) -> Result<String, String> {
    let out = Command::new("sh")
        .args(["-c", COMMENT_REPLY, "comment-reply"])
        .args(args)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("Could not run sh: {e}"))?;
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).trim().to_string();
    if out.status.success() { Ok(text(&out.stdout)) } else { Err(text(&out.stderr)) }
}

#[cfg(test)]
#[path = "comment_reply_tests.rs"]
mod tests;
