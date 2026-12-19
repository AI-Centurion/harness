//! Reading a page of a session's log.

use super::*;

/// What an agent was asked, what it said and the tools it called, from the slice of the transcript at
/// `<session's projects/ child>/<transcript>.jsonl` that `cursor` picks. A tool result whose call is in an earlier slice
/// comes back as the call's entry, under the call's key, so the page can put it in place of the one it has.
pub fn transcript_log(
    claude: &Path,
    session_id: &str,
    transcript: &str,
    cursor: Cursor,
) -> Result<LogPage, String> {
    // Both come from the front end; keep them to plain names so the path stays inside projects/.
    if !safe_name(session_id) || !safe_name(transcript) {
        return Err("Not a transcript name.".into());
    }
    let Some(dir) = project_dir(claude, session_id) else {
        // A queue worker's conversation, started with `--session-id`, has no file until Claude Code writes its first message.
        return if transcript == session_id {
            Ok(LogPage::default())
        } else {
            Err("The session's transcripts were not found.".into())
        };
    };
    let path = dir.join(format!("{transcript}.jsonl"));
    let mut file = std::fs::File::open(&path).map_err(|_| "The transcript could not be read.")?;
    let len = file.metadata().map_err(|e| e.to_string())?.len();
    let (lines, start, end) = match cursor {
        // A transcript shorter than the page has read was written again: open it afresh.
        Cursor::After(after) if after <= len => read_page_after(&path, after),
        Cursor::Before(before) => read_page_back(&mut file, before.min(len)),
        _ => read_page_back(&mut file, len),
    };
    // Sidechain lines are another agent's.
    let lines: Vec<Value> = lines
        .into_iter()
        .filter(|v| v["isSidechain"] != true)
        .collect();
    let (calls, results) = late_records(&mut file, cursor, &lines, start, end);
    let found: HashMap<&str, &Value> = lines
        .iter()
        .chain(&results)
        .filter_map(|v| Some((v["message"]["content"][0]["tool_use_id"].as_str()?, v)))
        .collect();
    let mut entries: Vec<Entry> = calls
        .iter()
        .chain(&lines)
        .flat_map(|v| log_lines(v, &found))
        .collect();
    if start == 0 {
        mark_task(&mut entries);
    }
    Ok(LogPage {
        entries,
        start,
        end,
    })
}

/// The records outside the slice `start..end` of `file` that `lines`, read from it for `cursor`, needs: for a refresh,
/// the calls of the results it holds; for an earlier page, the results of the calls it holds, which the page after it
/// may hold. Calls first, then results.
pub(super) fn late_records(
    file: &mut std::fs::File,
    cursor: Cursor,
    lines: &[Value],
    start: u64,
    end: u64,
) -> (Vec<Value>, Vec<Value>) {
    match cursor {
        Cursor::After(_) => (
            find_records(
                LinesBack::new(file, start).map(|(_, l)| l),
                orphan_results(lines),
                call_ids,
            ),
            Vec::new(),
        ),
        Cursor::Before(_) => (
            Vec::new(),
            find_records(lines_from(file, end), unanswered_calls(lines), result_id),
        ),
        Cursor::Open => (Vec::new(), Vec::new()),
    }
}

/// The first message of a transcript is the agent's task.
pub(super) fn mark_task(entries: &mut [Entry]) {
    let Some(first) = entries
        .iter_mut()
        .find(|e| matches!(e.kind, Kind::Message { .. }))
    else {
        return;
    };
    let Kind::Message { text, auto } = &mut first.kind else {
        return;
    };
    let (text, auto) = (std::mem::take(text), *auto);
    first.kind = Kind::Task { text, auto };
}

/// The JSON lines of the page that ends at byte `from` of `file`, with the offsets it starts and ends at. Read back
/// line by line until it holds `PAGE_MESSAGES` messages; it starts at the line of the oldest of them, or at the start
/// of the file when no message comes before that line. A line `from` cuts short, still being written, is left out.
pub(super) fn read_page_back(file: &mut std::fs::File, from: u64) -> (Vec<Value>, u64, u64) {
    let mut back = LinesBack::new(file, from);
    // The cut-off line `from` ends in, empty when it ends a line.
    let end = back.next().map_or(0, |(at, _)| at);
    let mut read: Vec<(u64, Option<Value>)> = Vec::new();
    let mut messages = 0;
    // The lines read when the page first held enough messages.
    let mut full = None;
    for (at, line) in back {
        let v = serde_json::from_slice::<Value>(&line).ok();
        let count = v.as_ref().map_or(0, count_messages);
        if let Some(full) = full.filter(|_| count > 0) {
            // An older message: the page starts at the line of its own oldest one.
            read.truncate(full);
            let start = read.last().map_or(end, |(at, _)| *at);
            return (oldest_first(read), start, end);
        }
        read.push((at, v));
        messages += count;
        if messages >= PAGE_MESSAGES && full.is_none() {
            full = Some(read.len());
        }
    }
    // No message before these: the page reaches back to the start of the transcript.
    (oldest_first(read), 0, end)
}

/// The records among lines `read` newest first, oldest first; lines that are not JSON are left out.
pub(super) fn oldest_first(read: Vec<(u64, Option<Value>)>) -> Vec<Value> {
    read.into_iter().rev().filter_map(|(_, v)| v).collect()
}

/// The messages in record `v`: the entries of the user's, the agent's or Harness's text it gives.
pub(super) fn count_messages(v: &Value) -> usize {
    if v["isSidechain"] == true {
        return 0;
    }
    log_lines(v, &HashMap::new())
        .iter()
        .filter(|e| {
            matches!(
                e.kind,
                Kind::Task { .. } | Kind::Message { .. } | Kind::Text { .. }
            )
        })
        .count()
}

/// The whole JSON lines of the transcript at `path` from byte `from` on, with the offsets they start and end at. A last
/// line without its newline is still being written: it is left for the next read.
pub(super) fn read_page_after(path: &Path, from: u64) -> (Vec<Value>, u64, u64) {
    let mut scan = NewLines {
        offset: from,
        lines: Vec::new(),
    };
    scan_new_lines(path, &mut scan);
    (scan.lines, from, scan.offset)
}
