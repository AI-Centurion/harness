//! Calls to Slack's Web API through /usr/bin/curl. The request, token included, goes to curl as a config file on its
//! standard input, so no secret is ever on a command line.

use std::io::Write;
use std::process::{Command, Stdio};

use serde_json::Value;

use super::CLIENT_ID;

/// What signing in gets: the user token, the token that renews it, and who and where it is for.
#[derive(Debug, PartialEq)]
pub struct Tokens {
    pub access: String,
    pub refresh: String,
    /// Seconds until `access` runs out.
    pub expires_in: i64,
    pub user_id: String,
    pub team_id: String,
    pub team: String,
    /// The user scopes the token was granted.
    pub scopes: Vec<String>,
}

/// The user's name and the workspace's address, from `auth.test`.
#[derive(Debug, PartialEq)]
pub struct Who {
    pub user: String,
    pub url: String,
}

/// Trades the code Slack sent back for tokens: with the PKCE verifier, and no client secret.
pub fn exchange(code: &str, verifier: &str, redirect_uri: &str) -> Result<Tokens, String> {
    let fields = [("client_id", CLIENT_ID), ("code", code), ("code_verifier", verifier), ("redirect_uri", redirect_uri)];
    tokens(&call("oauth.v2.access", None, &fields)?)
}

/// Renews the user token with the refresh token, which Slack replaces too: with the client ID, and no client secret.
pub fn refresh(refresh_token: &str) -> Result<Tokens, String> {
    let fields = [("client_id", CLIENT_ID), ("grant_type", "refresh_token"), ("refresh_token", refresh_token)];
    tokens(&call("oauth.v2.access", None, &fields)?)
}

pub fn auth_test(token: &str) -> Result<Who, String> {
    let v = call("auth.test", Some(token), &[])?;
    Ok(Who { user: text(&v["user"]), url: text(&v["url"]) })
}

/// Posts `text` as the user to `channel`, as a reply under `thread_ts` when given.
pub fn post_message(token: &str, channel: &str, text: &str, thread_ts: Option<&str>) -> Result<(), String> {
    let mut fields = vec![("channel", channel), ("text", text)];
    fields.extend(thread_ts.map(|ts| ("thread_ts", ts)));
    call("chat.postMessage", Some(token), &fields)?;
    Ok(())
}

/// Tells Slack to drop `token`; best effort, as signing out goes on either way.
pub fn revoke(token: &str) {
    let _ = call("auth.revoke", Some(token), &[]);
}

/// The tokens in an `oauth.v2.access` answer: under `authed_user` after a sign-in, at the top after a refresh.
pub fn tokens(v: &Value) -> Result<Tokens, String> {
    let user = if v["authed_user"]["access_token"].is_string() { &v["authed_user"] } else { v };
    let access = text(&user["access_token"]);
    if access.is_empty() {
        return Err("Slack did not send a user token.".into());
    }
    Ok(Tokens {
        access,
        refresh: text(&user["refresh_token"]),
        expires_in: user["expires_in"].as_i64().unwrap_or(0),
        user_id: [&user["id"], &v["user_id"]].into_iter().map(text).find(|t| !t.is_empty()).unwrap_or_default(),
        team_id: text(&v["team"]["id"]),
        team: text(&v["team"]["name"]),
        scopes: text(&user["scope"]).split(',').filter(|s| !s.is_empty()).map(String::from).collect(),
    })
}

pub fn text(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_string()
}

/// Why a call to Slack gave no answer to use. As text, a sentence for the user or the log.
#[derive(Debug, PartialEq)]
pub enum CallError {
    /// Slack answered `method` with an error, `reason`, such as `channel_not_found`.
    Refused { method: String, reason: String },
    /// Slack could not be reached or its answer could not be read.
    NoAnswer(String),
}

impl CallError {
    /// Whether Slack refused only because it was asked too often, so the same call can work later.
    pub fn is_rate_limit(&self) -> bool {
        matches!(self, Self::Refused { reason, .. } if reason == "ratelimited")
    }
}

impl std::fmt::Display for CallError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Self::Refused { method, reason } => write!(f, "Slack refused {method}: {reason}"),
            Self::NoAnswer(why) => f.write_str(why),
        }
    }
}

impl From<CallError> for String {
    fn from(e: CallError) -> Self {
        e.to_string()
    }
}

/// Posts `fields` to Slack's `method`, with `token` as the bearer when given; its answer, or what Slack said was wrong.
pub fn call(method: &str, token: Option<&str>, fields: &[(&str, &str)]) -> Result<Value, CallError> {
    let out = curl(&config(method, token, fields)).map_err(CallError::NoAnswer)?;
    let v: Value = serde_json::from_slice(&out).map_err(|_| CallError::NoAnswer(format!("Slack's answer to {method} could not be read.")))?;
    if v["ok"] != true {
        return Err(CallError::Refused { method: method.to_string(), reason: v["error"].as_str().unwrap_or("no reason given").to_string() });
    }
    Ok(v)
}

/// curl's config for the call: HTTPS only, at most 20 seconds, the body as form fields.
pub fn config(method: &str, token: Option<&str>, fields: &[(&str, &str)]) -> String {
    let mut config = format!("url = {}\nproto = \"=https\"\nmax-time = 20\nsilent\nrequest = POST\n", quote(&format!("https://slack.com/api/{method}")));
    if let Some(token) = token {
        config += &format!("header = {}\n", quote(&format!("Authorization: Bearer {token}")));
    }
    for (name, value) in fields {
        config += &format!("data-urlencode = {}\n", quote(&format!("{name}={value}")));
    }
    config
}

/// A value in curl's config syntax: in double quotes, with backslashes, quotes and line breaks escaped.
pub(super) fn quote(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n").replace('\r', "\\r"))
}

/// Runs curl with `config` on its standard input; what it wrote out.
pub(super) fn curl(config: &str) -> Result<Vec<u8>, String> {
    let mut child = Command::new("/usr/bin/curl")
        .args(["--config", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Could not run curl: {e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(config.as_bytes());
    }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err("Could not reach Slack.".into());
    }
    Ok(out.stdout)
}
