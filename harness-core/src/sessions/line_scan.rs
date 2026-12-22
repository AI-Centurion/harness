//! Scanning a records file line by line, forwards and back.

use super::*;

/// The lines a refresh of the log reads, as `scan_new_lines` reads them.
#[derive(Default)]
pub(super) struct NewLines {
    pub(super) offset: u64,
    pub(super) lines: Vec<Value>,
}

impl LineScan for NewLines {
    fn offset(&mut self) -> &mut u64 {
        &mut self.offset
    }

    fn note(&mut self, text: &str) {
        self.lines.extend(serde_json::from_str::<Value>(text).ok());
    }
}

/// The tool calls in `lines`, by id, whose results `lines` does not hold.
pub(super) fn unanswered_calls(lines: &[Value]) -> HashSet<String> {
    let answered: HashSet<String> = lines.iter().flat_map(result_id).collect();
    lines
        .iter()
        .flat_map(call_ids)
        .filter(|id| !answered.contains(id))
        .collect()
}

/// The tool results in `lines`, by their calls' ids, whose calls `lines` does not hold.
pub(super) fn orphan_results(lines: &[Value]) -> HashSet<String> {
    let called: HashSet<String> = lines.iter().flat_map(call_ids).collect();
    lines
        .iter()
        .flat_map(result_id)
        .filter(|id| !called.contains(id))
        .collect()
}

/// The ids of the tool calls in record `v`.
pub(super) fn call_ids(v: &Value) -> Vec<String> {
    let blocks = v["message"]["content"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|b| v["type"] == "assistant" && b["type"] == "tool_use");
    blocks
        .filter_map(|b| b["id"].as_str().map(String::from))
        .collect()
}

/// The id of the call whose result record `v` holds; none for other records.
pub(super) fn result_id(v: &Value) -> Vec<String> {
    v["message"]["content"][0]["tool_use_id"]
        .as_str()
        .map(String::from)
        .into_iter()
        .collect()
}

/// The records among `lines` that hold the calls or results `ids` names, as `holds` reads a record's ids; reading stops
/// once each id is found, or after `MAX_WINDOW_BYTES`.
pub(super) fn find_records(
    lines: impl Iterator<Item = Vec<u8>>,
    mut ids: HashSet<String>,
    holds: fn(&Value) -> Vec<String>,
) -> Vec<Value> {
    let mut found = Vec::new();
    let mut read = 0;
    for line in lines {
        if ids.is_empty() || read > MAX_WINDOW_BYTES {
            break;
        }
        read += line.len() as u64;
        // Only a line that names an id is parsed.
        let text = String::from_utf8_lossy(&line);
        if !ids.iter().any(|id| text.contains(id.as_str())) {
            continue;
        }
        let Ok(v) = serde_json::from_str::<Value>(&text) else {
            continue;
        };
        let wanted = ids.len();
        for id in holds(&v) {
            ids.remove(&id);
        }
        if ids.len() < wanted {
            found.push(v);
        }
    }
    found
}

/// The lines of `file` from byte `from` on, read as they are wanted.
pub(super) fn lines_from(
    file: &mut std::fs::File,
    from: u64,
) -> impl Iterator<Item = Vec<u8>> + '_ {
    let at = file.seek(SeekFrom::Start(from)).is_ok();
    at.then(|| BufReader::new(file).split(b'\n').map_while(Result::ok))
        .into_iter()
        .flatten()
}

/// The bytes `LinesBack` reads at a time.
pub(super) const BACK_CHUNK: u64 = 64 * 1024;

/// The lines of a file before a byte offset, newest first, each with the offset it starts at. The first is the part
/// of a line before the offset: empty when the offset starts a line.
pub(super) struct LinesBack<'a> {
    file: &'a mut std::fs::File,
    /// Where `buf` starts in the file.
    pos: u64,
    /// The bytes from `pos` up to the end of the next line, without its newline.
    buf: Vec<u8>,
    done: bool,
}

impl<'a> LinesBack<'a> {
    pub(super) fn new(file: &'a mut std::fs::File, from: u64) -> Self {
        LinesBack {
            file,
            pos: from,
            buf: Vec::new(),
            done: false,
        }
    }
}

impl Iterator for LinesBack<'_> {
    type Item = (u64, Vec<u8>);

    fn next(&mut self) -> Option<Self::Item> {
        while !self.done {
            if let Some(i) = self.buf.iter().rposition(|&b| b == b'\n') {
                let line = self.buf.split_off(i + 1);
                self.buf.truncate(i);
                return Some((self.pos + i as u64 + 1, line));
            }
            if self.pos == 0 {
                self.done = true;
                return Some((0, std::mem::take(&mut self.buf)));
            }
            let n = self.pos.min(BACK_CHUNK);
            let mut chunk = vec![0; n as usize];
            self.pos -= n;
            if self
                .file
                .seek(SeekFrom::Start(self.pos))
                .and_then(|_| self.file.read_exact(&mut chunk))
                .is_err()
            {
                self.done = true;
                return None;
            }
            chunk.append(&mut self.buf);
            self.buf = chunk;
        }
        None
    }
}

pub(super) fn safe_name(s: &str) -> bool {
    !s.is_empty()
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// What one transcript holds, read a little further at each poll by `scan_new_lines`.
pub(super) trait LineScan: Default {
    /// How far the transcript has been read, in bytes.
    fn offset(&mut self) -> &mut u64;
    /// Adds what the transcript line `text` holds.
    fn note(&mut self, text: &str);
}

/// Reads the transcript at `path` on from `scan`'s offset, adding each whole line to `scan`.
/// Starts over if the file is shorter than the offset.
pub(super) fn scan_new_lines<S: LineScan>(path: &Path, scan: &mut S) {
    let Ok(mut file) = std::fs::File::open(path) else {
        return;
    };
    if file.metadata().map_or(0, |m| m.len()) < *scan.offset() {
        *scan = S::default();
    }
    if file.seek(SeekFrom::Start(*scan.offset())).is_err() {
        return;
    }
    let mut reader = BufReader::new(file);
    let mut line = Vec::new();
    loop {
        line.clear();
        // A last line without its newline is still being written: leave it for the next poll.
        if !matches!(reader.read_until(b'\n', &mut line), Ok(n) if n > 0) || !line.ends_with(b"\n")
        {
            break;
        }
        *scan.offset() += line.len() as u64;
        if let Ok(text) = std::str::from_utf8(&line) {
            scan.note(text);
        }
    }
}
