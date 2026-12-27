//! Creating the main login's token for GitHub runners without a terminal on screen: `claude setup-token` runs in a hidden
//! pseudo-terminal, and Harness reads the token it prints and saves it in the Keychain. The token goes nowhere else: not
//! to the page, the log or an error. No Tauri.

use portable_pty::CommandBuilder;
use serde::Serialize;

use crate::terminal::Terminals;

/// Wide enough that neither the token nor the sign-in link wraps onto a second line.
const COLUMNS: u16 = 1000;
const ROWS: u16 = 50;
/// The most output kept; the token comes last, so the start is dropped first.
const KEPT_OUTPUT: usize = 256 * 1024;

const TOKEN_PREFIX: &str = "sk-ant-oat";

/// How creating the token is going, for the page.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "state", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Progress {
    /// Waiting for the user to approve access in the browser. `sign_in_link` is the address `claude setup-token` prints
    /// for when the browser does not open; `code_asked`, whether it asks for the code that page then shows.
    Waiting { sign_in_link: Option<String>, code_asked: bool },
    /// The token is in the Keychain; nothing follows.
    Saved,
    /// Why no token was saved; nothing follows.
    Failed { reason: String },
}

/// The hidden terminal's id among the `Terminals` for attempt `run`, an id the page gives each attempt so that ending one
/// cannot end another.
fn terminal_id(run: &str) -> String {
    format!("main-token-{run}")
}

/// Runs `cmd` (`claude setup-token`) hidden as attempt `run`, tells `on_progress` how it goes, and saves the token it
/// prints with `save` once it has exited.
pub fn start(
    terms: &Terminals,
    run: &str,
    cmd: CommandBuilder,
    save: impl Fn(&str) -> Result<(), String> + Send + 'static,
    mut on_progress: impl FnMut(Progress) + Send + 'static,
) -> Result<(), String> {
    let mut output = Output { bytes: Vec::new(), told: Progress::Waiting { sign_in_link: None, code_asked: false } };
    on_progress(output.told.clone());
    terms.spawn(&terminal_id(run), cmd, ROWS, COLUMNS, move |chunk| {
        // An empty chunk is the end: the command has exited.
        if chunk.is_empty() {
            on_progress(finish(&screen_text(&output.bytes), &save));
        } else if let Some(progress) = output.add(chunk) {
            on_progress(progress);
        }
    })
}

/// What `claude setup-token` has printed so far, and what the page was last told.
struct Output {
    bytes: Vec<u8>,
    told: Progress,
}

impl Output {
    /// Adds `chunk` to the output; the progress to tell the page, when it has changed.
    fn add(&mut self, chunk: Vec<u8>) -> Option<Progress> {
        self.bytes.extend(chunk);
        if self.bytes.len() > KEPT_OUTPUT {
            self.bytes.drain(..self.bytes.len() - KEPT_OUTPUT);
        }
        let now = waiting(&screen_text(&self.bytes));
        (now != self.told).then(|| {
            self.told = now.clone();
            now
        })
    }
}

/// Types the code the sign-in page showed into attempt `run`'s `claude setup-token`, then Enter.
pub fn send_code(terms: &Terminals, run: &str, code: &str) -> Result<(), String> {
    let code = code.trim();
    if code.is_empty() || code.len() > 500 || code.chars().any(char::is_control) {
        return Err("Paste the code the sign-in page shows.".into());
    }
    terms.write(&terminal_id(run), format!("{code}\r").as_bytes())
}

/// Ends attempt `run`'s `claude setup-token`, if it still runs, without saving a token.
pub fn cancel(terms: &Terminals, run: &str) -> Result<(), String> {
    terms.close(&terminal_id(run))
}

/// What the page is told while `claude setup-token` runs, from what it has printed so far.
fn waiting(text: &str) -> Progress {
    let sign_in_link = text.split_whitespace().rev().find(|w| w.starts_with("https://") && w.contains("oauth")).map(str::to_string);
    Progress::Waiting { sign_in_link, code_asked: text.contains("Paste code") }
}

/// The end once `claude setup-token` has exited, having printed `text`: its token saved, or why not.
fn finish(text: &str, save: impl Fn(&str) -> Result<(), String>) -> Progress {
    let Some(token) = find_token(text) else {
        let ended = "`claude setup-token` ended without printing a token.";
        let reason = last_line(text).map_or_else(|| ended.to_string(), |line| format!("{ended} It said: {line}"));
        return Progress::Failed { reason };
    };
    match save(token) {
        Ok(()) => Progress::Saved,
        // save_main_token's errors never hold the token.
        Err(reason) => Progress::Failed { reason },
    }
}

/// The last token `text` holds, whole.
fn find_token(text: &str) -> Option<&str> {
    let start = text.rfind(TOKEN_PREFIX)?;
    let rest = &text[start..];
    let end = rest.find(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_')).unwrap_or(rest.len());
    Some(&rest[..end])
}

/// The last line of `text` with anything in it, unless it holds part of a token.
fn last_line(text: &str) -> Option<&str> {
    text.lines().map(str::trim).rfind(|l| !l.is_empty()).filter(|l| !l.contains("sk-ant"))
}

/// `bytes` as text without the terminal's escape codes or other control characters but line breaks.
fn screen_text(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes);
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\x1b' => skip_escape(&mut chars, &mut out),
            '\n' => out.push('\n'),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out
}

/// Skips the rest of an escape code that `chars` has just started. A cursor move to the right puts a space in `out`, so
/// the words on either side stay apart.
fn skip_escape(chars: &mut std::iter::Peekable<std::str::Chars>, out: &mut String) {
    match chars.next() {
        // CSI: parameters, then one final character from @ to ~.
        Some('[') => {
            if chars.find(|c| ('@'..='~').contains(c)) == Some('C') {
                out.push(' ');
            }
        }
        Some(']' | 'P' | 'X' | '^' | '_') => skip_string(chars),
        // A character set: one more character.
        Some('(' | ')') => {
            chars.next();
        }
        _ => {}
    }
}

/// Skips the rest of an OSC or other string escape: up to BEL or ESC \.
fn skip_string(chars: &mut std::iter::Peekable<std::str::Chars>) {
    while let Some(c) = chars.next() {
        if c == '\x07' || (c == '\x1b' && chars.next_if_eq(&'\\').is_some()) {
            return;
        }
    }
}

#[cfg(test)]
mod tests;
