//! Calls to Cloudflare through /usr/bin/curl. The request, token included, goes to curl as a config on its standard
//! input, so no secret is ever on a command line; file uploads go as files in a private temporary folder.

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use serde_json::Value;

/// Cloudflare's API.
pub const API: &str = "https://api.cloudflare.com/client/v4";

pub enum Body<'a> {
    Empty,
    Json(&'a Value),
    Form(&'a [(&'a str, &'a str)]),
    Multipart(&'a [Part]),
}

/// One part of a multipart upload: a file, sent under `name` with `mime` as its type.
pub struct Part {
    pub name: String,
    pub file: PathBuf,
    pub mime: &'static str,
}

pub struct Request<'a> {
    pub method: &'a str,
    pub url: String,
    pub token: &'a str,
    pub headers: &'a [(&'a str, &'a str)],
    pub body: Body<'a>,
}

/// A call to Cloudflare's API: its `result`, or what Cloudflare said was wrong, as `what` failing.
pub fn call(request: &Request, what: &str) -> Result<Value, String> {
    check(send(request)?, what)
}

/// The `result` of an answer from Cloudflare's API, or what Cloudflare said was wrong, as `what` failing.
pub fn check(v: Value, what: &str) -> Result<Value, String> {
    if v["success"] == true {
        return Ok(v["result"].clone());
    }
    Err(format!("Cloudflare refused to {what}: {}", errors(&v)))
}

/// The error codes in an answer from Cloudflare's API.
pub fn codes(v: &Value) -> Vec<i64> {
    v["errors"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|e| e["code"].as_i64())
        .collect()
}

/// The messages in an answer from Cloudflare's API, with their codes.
fn errors(v: &Value) -> String {
    let all: Vec<String> = v["errors"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|e| {
            format!(
                "{} ({})",
                e["message"].as_str().unwrap_or("no reason given"),
                e["code"]
            )
        })
        .collect();
    if all.is_empty() {
        "no reason given".into()
    } else {
        all.join("; ")
    }
}

/// Sends the request; the JSON it answers, whatever the HTTP status.
pub fn send(request: &Request) -> Result<Value, String> {
    let out = curl(&config(request))?;
    serde_json::from_slice(&out).map_err(|_| "Cloudflare's answer could not be read.".into())
}

/// curl's config for the request: HTTPS only, at most 60 seconds.
pub fn config(r: &Request) -> String {
    let mut config = format!(
        "url = {}\nproto = \"=https\"\nmax-time = 60\nsilent\nrequest = {}\n",
        quote(&r.url),
        r.method
    );
    if !r.token.is_empty() {
        config += &format!(
            "header = {}\n",
            quote(&format!("Authorization: Bearer {}", r.token))
        );
    }
    for (name, value) in r.headers {
        config += &format!("header = {}\n", quote(&format!("{name}: {value}")));
    }
    match &r.body {
        Body::Empty => {}
        Body::Json(v) => {
            config += "header = \"Content-Type: application/json\"\n";
            config += &format!("data-binary = {}\n", quote(&v.to_string()));
        }
        Body::Form(fields) => {
            for (name, value) in *fields {
                config += &format!("data-urlencode = {}\n", quote(&format!("{name}={value}")));
            }
        }
        Body::Multipart(parts) => {
            for p in *parts {
                config += &format!(
                    "form = {}\n",
                    quote(&format!("{}=@{};type={}", p.name, p.file.display(), p.mime))
                );
            }
        }
    }
    config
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

/// Runs curl with `config` on its standard input; what it wrote out.
fn curl(config: &str) -> Result<Vec<u8>, String> {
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
        return Err("Could not reach Cloudflare.".into());
    }
    Ok(out.stdout)
}
