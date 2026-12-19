//! The tokens each pull request's sessions spent, read from their transcripts.

use super::*;

/// One transcript as `pull_request_tokens` needs it, and how far it has been read.
#[derive(Default)]
pub struct TokenScan {
    offset: u64,
    /// By message and request id, as a message is written once per content block: the record's folder, branch,
    /// and its input, output, cache read and cache write tokens.
    messages: HashMap<String, (String, String, [u64; 4])>,
}

/// Scans by transcript path, so a poll reads only what was written since the last one.
pub type TokenScans = Mutex<HashMap<PathBuf, TokenScan>>;

/// The input, output, cache read and cache write tokens of the sessions in Claude Code's folders `dirs` that worked
/// on `branch` of the repository at `repo`: every message of the sessions `sessions` (the queue workers Harness started
/// on the branch, by session id), and every message written on that branch in the repository or in one of its working
/// trees under `trees`. Not by a working tree's path: a slot of the pool serves one branch after another.
pub fn pull_request_tokens(
    scans: &TokenScans,
    dirs: &[PathBuf],
    repo: &str,
    branch: &str,
    trees: &str,
    sessions: &[String],
) -> Result<[u64; 4], String> {
    let under =
        |p: &str, root: &str| p == root || p.strip_prefix(root).is_some_and(|r| r.starts_with('/'));
    let mut scans = scans.lock().map_err(|e| e.to_string())?;
    let mut counted: HashMap<&str, [u64; 4]> = HashMap::new();
    let paths: HashSet<PathBuf> = dirs.iter().flat_map(|d| transcripts(d, u64::MAX)).collect();
    for path in &paths {
        let scan = scans.entry(path.clone()).or_default();
        if std::fs::metadata(path).map_or(0, |m| m.len()) < scan.offset {
            *scan = TokenScan::default();
        }
        let TokenScan { offset, messages } = scan;
        each_new_line(path, offset, |line| read_tokens(line, messages));
    }
    for path in &paths {
        let tied = session_of(path).is_some_and(|s| sessions.iter().any(|t| t == s));
        for (id, (cwd, b, tokens)) in &scans[path].messages {
            if tied || (b == branch && (under(cwd, repo) || under(cwd, trees))) {
                counted.insert(id, *tokens);
            }
        }
    }
    Ok(counted
        .values()
        .fold([0; 4], |a, t| std::array::from_fn(|i| a[i] + t[i])))
}

/// The session a transcript belongs to: its name, or for one in a `subagents` folder (`<session>/subagents/<agent>.jsonl`,
/// from an older transcript or a session started outside Harness) its session's.
pub(super) fn session_of(path: &Path) -> Option<&str> {
    let parent = path.parent()?;
    // `subagents` is Claude Code's folder for the agents a session starts with its Agent tool.
    let file = if parent.file_name()? == "subagents" {
        parent.parent()?
    } else {
        path
    };
    file.file_stem()?.to_str()
}

/// Adds one transcript line to a `TokenScan`'s messages.
pub(super) fn read_tokens(line: &[u8], messages: &mut HashMap<String, (String, String, [u64; 4])>) {
    // Most lines carry no usage, so they skip the JSON parser.
    if !has(line, b"\"usage\"") {
        return;
    }
    let Ok(v) = serde_json::from_slice::<Value>(line) else {
        return;
    };
    let usage = &v["message"]["usage"];
    let (true, Some(id)) = (
        v["type"] == "assistant" && usage.is_object(),
        v["message"]["id"].as_str(),
    ) else {
        return;
    };
    let n = |k: &str| usage[k].as_u64().unwrap_or(0);
    let tokens = [
        n("input_tokens"),
        n("output_tokens"),
        n("cache_read_input_tokens"),
        n("cache_creation_input_tokens"),
    ];
    let key = format!("{id}/{}", v["requestId"].as_str().unwrap_or_default());
    let cwd = v["cwd"].as_str().unwrap_or_default();
    messages.insert(
        key,
        (
            cwd.to_string(),
            v["gitBranch"].as_str().unwrap_or_default().to_string(),
            tokens,
        ),
    );
}

/// The hour, message id and price-weighted tokens of an assistant record.
pub(super) fn assistant_tokens(line: &[u8]) -> Option<(u64, String, f64)> {
    let v: Value = serde_json::from_slice(line).ok()?;
    if v["type"] != "assistant" {
        return None;
    }
    let usage = &v["message"]["usage"];
    let n = |k: &str| usage[k].as_f64().unwrap_or(0.0);
    // shortcut: every model is weighted alike, by its ratios of input, cache and output prices; use each model's prices if projects run on different models.
    let tokens = n("input_tokens")
        + 1.25 * n("cache_creation_input_tokens")
        + 0.1 * n("cache_read_input_tokens")
        + 5.0 * n("output_tokens");
    Some((
        hour(v["timestamp"].as_str()?)?,
        v["message"]["id"].as_str()?.to_string(),
        tokens,
    ))
}

/// The unix hour of a UTC time such as `2026-12-06T12:34:56.789Z`.
pub(super) fn hour(t: &str) -> Option<u64> {
    u64::try_from(crate::sessions::unix_secs(t)? as i64 / 3600).ok()
}
