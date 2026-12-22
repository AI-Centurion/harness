//! Requests to Jira through /usr/bin/curl. The request, token included, goes to curl as a config file on its standard
//! input, so the token is never on a command line. Redirects are not followed, so it goes to no other address.

use std::io::Write;
use std::process::{Command, Stdio};

use ct_codecs::{Base64, Encoder};
use serde_json::Value;

use super::Login;

#[cfg(test)]
thread_local! {
    /// The program tests run in place of curl, so they never reach Jira.
    pub(super) static FAKE_CURL: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

fn curl_program() -> String {
    #[cfg(test)]
    return FAKE_CURL
        .with(|f| f.borrow().clone())
        .expect("a Jira test sets FAKE_CURL");
    #[cfg(not(test))]
    "/usr/bin/curl".into()
}

/// Why a request failed.
#[derive(Debug, PartialEq)]
pub(super) enum Failure {
    /// Jira did not take the email and token.
    SignIn,
    Other(String),
}

impl From<Failure> for String {
    fn from(failure: Failure) -> String {
        match failure {
            Failure::SignIn => "Jira did not accept the email and API token. Connect again in Settings, under Jira.".into(),
            Failure::Other(message) => message,
        }
    }
}

/// What Jira answers to a GET of `path`, with `query` added to it.
pub(super) fn get(login: &Login, path: &str, query: &[(&str, &str)]) -> Result<Value, Failure> {
    let mut config = format!(
        "url = {}\nget\n",
        quote(&format!("{}{path}", login.account.api))
    );
    for (name, value) in query {
        config += &format!("data-urlencode = {}\n", quote(&format!("{name}={value}")));
    }
    send(&(config + &authorization(login)))
}

/// What Jira answers to `body` posted to `path`; Null for an answer without a body.
pub(super) fn post(login: &Login, path: &str, body: &Value) -> Result<Value, Failure> {
    let url = quote(&format!("{}{path}", login.account.api));
    let config = format!(
        "url = {url}\nheader = \"Content-Type: application/json\"\ndata-raw = {}\n",
        quote(&body.to_string())
    );
    send(&(config + &authorization(login)))
}

/// What `url` answers without signing in.
pub(super) fn get_public(url: &str) -> Result<Value, Failure> {
    send(&format!("url = {}\n", quote(url)))
}

fn authorization(login: &Login) -> String {
    let pair = Base64::encode_to_string(format!("{}:{}", login.account.email, login.token))
        .unwrap_or_default();
    format!(
        "header = {}\n",
        quote(&format!("Authorization: Basic {pair}"))
    )
}

/// A value in curl's config syntax: in double quotes, with backslashes, quotes and line breaks escaped.
fn quote(s: &str) -> String {
    format!(
        "\"{}\"",
        s.replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('\n', "\\n")
            .replace('\r', "\\r")
    )
}

/// Runs curl with `config` on its standard input, and reads the status it writes after the answer.
fn send(config: &str) -> Result<Value, Failure> {
    let config = format!("{config}header = \"Accept: application/json\"\nproto = \"=https\"\nmax-time = 20\nsilent\nwrite-out = \"\\n%{{http_code}}\"\n");
    let mut child = Command::new(curl_program())
        .args(["--config", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| Failure::Other(format!("Could not run curl: {e}")))?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(config.as_bytes());
    }
    let out = child
        .wait_with_output()
        .map_err(|e| Failure::Other(e.to_string()))?;
    if !out.status.success() {
        return Err(Failure::Other("Could not reach Jira.".into()));
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let (body, status) = text.rsplit_once('\n').unwrap_or(("", &text));
    answer(body, status.trim())
}

fn answer(body: &str, status: &str) -> Result<Value, Failure> {
    match status {
        "401" => Err(Failure::SignIn),
        s if s.starts_with('2') && body.trim().is_empty() => Ok(Value::Null),
        s if s.starts_with('2') => serde_json::from_str(body)
            .map_err(|_| Failure::Other("Jira's answer could not be read.".into())),
        _ => Err(Failure::Other(refusal(
            &serde_json::from_str(body).unwrap_or_default(),
            status,
        ))),
    }
}

/// What Jira said was wrong: its `errorMessages`, and the message of each field in `errors`.
fn refusal(body: &Value, status: &str) -> String {
    let general = body["errorMessages"].as_array().into_iter().flatten();
    let by_field = body["errors"]
        .as_object()
        .into_iter()
        .flat_map(|fields| fields.values());
    let messages: Vec<&str> = general.chain(by_field).filter_map(Value::as_str).collect();
    match (messages.is_empty(), status) {
        (false, _) => format!("Jira answered: {}", messages.join(" ")),
        (true, "403") => "Jira does not let this account do that.".into(),
        (true, "429") => "Jira is limiting requests. Try again in a few minutes.".into(),
        (true, _) => format!("Jira answered with status {status}."),
    }
}
