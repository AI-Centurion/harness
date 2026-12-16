//! Following every agent's outbox as it grows, and what each tail has seen.

use super::*;

/// What the reader thread (`watch`) has read of an agent's outbox: how far, each message Harness does not know, kept
/// raw for the session log, and the session id the newest message gives.
#[derive(Default)]
pub(super) struct Tail {
    offset: u64,
    unknown: Vec<Value>,
    session: Option<String>,
}

pub(super) static TAILS: LazyLock<Mutex<HashMap<String, Tail>>> = LazyLock::new(Default::default);

/// Starts the thread that reads every agent's outbox as it grows, twice a second. Each message is taken on its own:
/// a turn nobody asked for, or several results for one message sent, reads like any other.
pub fn watch() {
    std::thread::spawn(|| loop {
        let names = ROOT.get().and_then(|r| std::fs::read_dir(r).ok()).into_iter().flatten().flatten();
        for name in names.filter_map(|e| e.file_name().into_string().ok()) {
            tail(&format!("{PREFIX}{name}"));
        }
        std::thread::sleep(Duration::from_millis(500));
    });
}

/// Reads what agent `handle`'s outbox gained since the last call, up to its last whole line.
pub(super) fn tail(handle: &str) {
    let Ok(path) = outbox(handle) else { return };
    let len = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    let mut tails = TAILS.lock().unwrap_or_else(|e| e.into_inner());
    let t = tails.entry(handle.to_string()).or_default();
    if len < t.offset {
        // The folder was made afresh.
        *t = Tail::default();
    }
    if len == t.offset {
        return;
    }
    let mut bytes = vec![];
    let Ok(mut f) = std::fs::File::open(&path) else { return };
    if f.seek(SeekFrom::Start(t.offset)).and_then(|_| f.read_to_end(&mut bytes)).is_err() {
        return;
    }
    let Some(end) = bytes.iter().rposition(|b| *b == b'\n') else { return };
    let mut limits = None;
    for m in read(&bytes[..=end], t.offset, &HashSet::new()).messages {
        match m {
            Message::Known(m) => {
                if let Some(id) = m.session_id() {
                    t.session = Some(id.to_string());
                }
                if m.is_rate_limit_event() {
                    limits = serde_json::to_value(&m).ok().and_then(|v| crate::usage::from_rate_limit_event(&v)).or(limits);
                }
                // `claude -p` never runs the status line that records the context window's size in a terminal; each
                // result gives it per model.
                // shortcut: the largest is taken as the main model's; a subagent on a model with a larger window would overstate it.
                if let (ClaudeOutput::Result(r), Some(dir)) = (m.as_ref(), USAGE.get()) {
                    if let Some(size) = r.model_usage.iter().flat_map(|u| u.values()).map(|u| u.context_window).max() {
                        crate::usage::record_context_window(dir, &r.session_id, size);
                    }
                }
            }
            // An event the crate cannot read, a field of a newer Claude Code for one, still carries the windows.
            Message::Unknown(v) => {
                limits = crate::usage::from_rate_limit_event(&v).or(limits);
                t.unknown.push(v);
            }
        }
    }
    t.offset += end as u64 + 1;
    record_usage(handle, limits);
}

/// Writes the account's usage from the last `rate_limit_event` of a read: `claude -p` never runs the status line that
/// writes it in a terminal. The first read after the app starts reads the whole outbox, so an event whose five-hour
/// window has reset already is old and left out, not to overwrite newer numbers another agent on the account wrote.
/// A DeepSeek agent writes none: DeepSeek has no Claude usage windows.
// shortcut: an old event whose window has not reset yet still overwrites until the next request; compare with the file if that shows.
pub(super) fn record_usage(handle: &str, limits: Option<(Option<Value>, Option<Value>)>) {
    let (Some((five, seven)), Some(dir), Some(account)) = (limits, USAGE.get(), account(handle)) else { return };
    if kind(handle) == Kind::DeepSeek {
        return;
    }
    let ended = five.as_ref().and_then(|w| w["resets_at"].as_u64()).is_some_and(|t| t <= crate::usage::now());
    if !ended {
        crate::usage::record(dir, account.trim(), five, seven);
    }
}

/// The messages of agent `handle`'s outbox that Harness does not know, raw, for the session log.
pub fn unknown(handle: &str) -> Vec<Value> {
    TAILS.lock().unwrap_or_else(|e| e.into_inner()).get(handle).map(|t| t.unknown.clone()).unwrap_or_default()
}

/// The session agent `handle` runs, from its outbox.
pub fn session_id(handle: &str) -> Option<String> {
    tail(handle);
    TAILS.lock().unwrap_or_else(|e| e.into_inner()).get(handle).and_then(|t| t.session.clone())
}
