//! Finding and reading a session's records file from its end.

use super::*;

pub(super) fn read_json(path: &Path) -> Option<Value> {
    serde_json::from_slice(&std::fs::read(path).ok()?).ok()
}

pub(super) fn is_recent(path: &Path, within: Duration) -> bool {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok())
        .is_some_and(|age| age < within)
}

pub(super) fn is_fable(model: Option<&str>) -> bool {
    model.is_some_and(|m| m.to_lowercase().contains("fable"))
}

/// The `projects/` child holding this session's transcript.
pub(super) fn project_dir(claude: &Path, id: &str) -> Option<PathBuf> {
    std::fs::read_dir(claude.join("projects"))
        .ok()?
        .flatten()
        .map(|e| e.path())
        .find(|p| p.join(format!("{id}.jsonl")).is_file())
}

/// The JSON lines at the end of a transcript, oldest first: enough for 256 KiB of conversation lines under 64 KiB each.
/// Transcripts run to megabytes and are polled, so only the tail is read. Lines of 64 KiB or more (a pasted
/// image is saved as base64 in its record) do not count toward the 256 KiB, so they cannot push the records
/// before them out; nor do records other than the user's and the agent's turns, such as the summary and the
/// tool listings Claude Code writes when it compacts a conversation. The window doubles until it holds enough,
/// up to 16 MiB.
pub(super) fn read_tail(path: &Path) -> Option<Vec<Value>> {
    read_back(path, |_| true)
}

/// As `read_tail`, with the window doubling further until `found` holds for its lines, up to the whole file or 16 MiB.
pub(super) fn read_back(path: &Path, found: impl Fn(&[Value]) -> bool) -> Option<Vec<Value>> {
    let mut file = std::fs::File::open(path).ok()?;
    let len = file.metadata().ok()?.len();
    let mut window = TAIL_BYTES as u64;
    loop {
        let start = len.saturating_sub(window);
        let tail = read_from(&mut file, start)?;
        let last = start == 0 || window >= MAX_WINDOW_BYTES;
        if let Some(lines) = parse_final_window(&tail, last, &found) {
            return Some(lines);
        }
        window *= 2;
    }
}

/// The bytes of conversation lines under `BIG_LINE_BYTES` that a tail window must hold before `read_back` parses it.
pub(super) const TAIL_BYTES: usize = 256 * 1024;
/// A line this long or longer, such as a pasted image saved as base64, does not count toward `TAIL_BYTES`.
pub(super) const BIG_LINE_BYTES: usize = 64 * 1024;
/// The widest window `read_back` reads.
pub(super) const MAX_WINDOW_BYTES: u64 = 16 * 1024 * 1024;

/// The bytes of `file` from `start` to its end.
pub(super) fn read_from(file: &mut std::fs::File, start: u64) -> Option<Vec<u8>> {
    file.seek(SeekFrom::Start(start)).ok()?;
    let mut tail = Vec::new();
    file.read_to_end(&mut tail).ok()?;
    Some(tail)
}

/// The JSON lines of window `tail` when `read_back` can stop there: it is the `last` window, or it holds enough small
/// conversation lines and `found` holds for them.
pub(super) fn parse_final_window(
    tail: &[u8],
    last: bool,
    found: impl Fn(&[Value]) -> bool,
) -> Option<Vec<Value>> {
    if !last && count_conversation_bytes(tail) < TAIL_BYTES {
        return None;
    }
    // The first line is usually cut off and fails to parse.
    let lines: Vec<Value> = String::from_utf8_lossy(tail)
        .lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect();
    (last || found(&lines)).then_some(lines)
}

/// The bytes of `tail` in lines under `BIG_LINE_BYTES` that are not kept beside the conversation (`is_aside`).
pub(super) fn count_conversation_bytes(tail: &[u8]) -> usize {
    // Each line with its newline.
    tail.split(|&b| b == b'\n')
        .filter(|l| l.len() < BIG_LINE_BYTES && !is_aside(l))
        .map(|l| l.len() + 1)
        .sum()
}

/// The fields of a transcript record that say whether it is one of the conversation's turns.
#[derive(Deserialize)]
pub(super) struct RecordHead {
    #[serde(rename = "type")]
    kind: Option<String>,
    #[serde(rename = "isCompactSummary", default)]
    compact_summary: bool,
}

/// Whether JSON `line` is a record Claude Code keeps beside the conversation: one typed other than user or assistant
/// (attachments, request copies, system notes), or a compaction's summary. The line cut off at a window's start
/// does not parse, so it counts, as a window could otherwise never hold its full size.
pub(super) fn is_aside(line: &[u8]) -> bool {
    serde_json::from_slice::<RecordHead>(line).is_ok_and(|r| {
        r.compact_summary
            || r.kind
                .as_deref()
                .is_some_and(|k| k != "user" && k != "assistant")
    })
}

/// Where Claude Code keeps the transcripts of conversations run in `folder`: a folder named by its path with each
/// character other than a letter or digit as `-`.
pub fn records_dir(claude: &Path, folder: &str) -> PathBuf {
    claude.join("projects").join(
        folder
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect::<String>(),
    )
}

/// Where session `id`'s transcript is: in `folder`'s `records_dir`, else in whichever `projects/` child holds it (a session
/// started in a folder its project no longer lists first), else `folder`'s, where a session not yet written will be.
pub fn session_dir(claude: &Path, folder: &str, id: &str) -> PathBuf {
    let main = records_dir(claude, folder);
    if main.join(format!("{id}.jsonl")).is_file() {
        return main;
    }
    project_dir(claude, id).unwrap_or(main)
}
