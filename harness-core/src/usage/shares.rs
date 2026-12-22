//! Each project's share of every account's usage, read from session transcripts.

use super::*;

/// The latest `shares`, written by the app's usage watcher and read by the project list.
pub static SHARES: Mutex<Vec<(String, [f64; 2])>> = Mutex::new(Vec::new());

/// One transcript's price-weighted tokens by hour (unix seconds / 3600), and how far it has been read.
#[derive(Default)]
pub struct Scan {
    offset: u64,
    hours: HashMap<u64, f64>,
    /// A message is written as one line per content block, each carrying the same usage, so it is counted once.
    seen: HashSet<String>,
}

/// Each project's estimated percent of its account's five-hour and weekly limits: the account's reported use, split in
/// proportion to the weighted tokens in the transcripts of each project's folders. `projects` holds each project's id,
/// account and Claude Code transcript folders, `windows` each account's (see `windows`); `scans` keeps what was read, so
/// a call reads only what was written since.
// shortcut: the account's use outside Harness is spread over its projects; subtract it if the bars read high.
// shortcut: a project that changed account mid-window is counted on its current one; split by record time if accounts change often.
pub fn shares(
    windows: &HashMap<String, Vec<(f64, u64, &'static str)>>,
    scans: &mut HashMap<PathBuf, Scan>,
    projects: &[(String, String, Vec<PathBuf>)],
) -> Vec<(String, [f64; 2])> {
    let now = now();
    let files: Vec<Vec<PathBuf>> = projects
        .iter()
        .map(|p| p.2.iter().flat_map(|f| transcripts(f, WEEK)).collect())
        .collect();
    // Files no longer listed are dropped.
    let mut old = std::mem::take(scans);
    for path in files.iter().flatten() {
        if !scans.contains_key(path) {
            let mut scan = old.remove(path).unwrap_or_default();
            read_new(path, &mut scan);
            scan.hours.retain(|h, _| (h + 1) * 3600 + WEEK > now);
            scans.insert(path.clone(), scan);
        }
    }
    let used = |i: usize, start: u64| -> f64 {
        files[i]
            .iter()
            .flat_map(|p| &scans[p].hours)
            .filter(|(h, _)| (*h + 1) * 3600 > start)
            .map(|(_, t)| t)
            .sum()
    };
    projects
        .iter()
        .enumerate()
        .map(|(i, (id, account, _))| {
            let windows = windows.get(account).map_or(&[][..], Vec::as_slice);
            let share = |name: &str, length: u64| {
                let Some(&(percent, resets, _)) = windows.iter().find(|w| w.2 == name && w.1 > now)
                else {
                    return 0.0;
                };
                let start = resets.saturating_sub(length);
                let all: f64 = projects
                    .iter()
                    .enumerate()
                    .filter(|(_, q)| q.1 == *account)
                    .map(|(j, _)| used(j, start))
                    .sum();
                if all > 0.0 {
                    percent * used(i, start) / all
                } else {
                    0.0
                }
            };
            (
                id.clone(),
                [share("five-hour", 5 * 60 * 60), share("weekly", WEEK)],
            )
        })
        .collect()
}

/// The transcripts in Claude Code's folder `dir`, those in `subagents` folders included, written within `max_age` seconds.
pub(super) fn transcripts(dir: &Path, max_age: u64) -> Vec<PathBuf> {
    let list = |d: &Path| {
        std::fs::read_dir(d)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
    };
    // `subagents` is Claude Code's folder for the agents a session starts with its Agent tool. Harness no longer starts
    // or shows them, but older transcripts and sessions started outside Harness still have one, and their tokens count.
    let agents = list(dir)
        .filter(|p| p.is_dir())
        .flat_map(|p| list(&p.join("subagents")));
    list(dir)
        .chain(agents)
        .filter(|p| p.extension().is_some_and(|x| x == "jsonl"))
        .filter(|p| {
            std::fs::metadata(p)
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.elapsed().ok())
                .is_some_and(|a| a.as_secs() < max_age)
        })
        .collect()
}

/// Adds what was written to `path` since the last read to `scan`, reading from the start again when the file got shorter.
pub(super) fn read_new(path: &Path, scan: &mut Scan) {
    if std::fs::metadata(path).map_or(0, |m| m.len()) < scan.offset {
        *scan = Scan::default();
    }
    let Scan {
        offset,
        hours,
        seen,
    } = scan;
    each_new_line(path, offset, |line| {
        // Most lines carry no usage, so they skip the JSON parser.
        if has(line, b"\"usage\"") {
            if let Some((hour, id, tokens)) =
                assistant_tokens(line).filter(|(_, id, _)| !seen.contains(id))
            {
                *hours.entry(hour).or_default() += tokens;
                seen.insert(id);
            }
        }
    });
}

pub(super) fn has(line: &[u8], part: &[u8]) -> bool {
    line.windows(part.len()).any(|w| w == part)
}

/// Hands `each` every whole line written to `path` from `offset` on, moving `offset` past it.
pub(super) fn each_new_line(path: &Path, offset: &mut u64, mut each: impl FnMut(&[u8])) {
    let Ok(file) = std::fs::File::open(path) else {
        return;
    };
    let mut reader = BufReader::new(file);
    if reader.seek(SeekFrom::Start(*offset)).is_err() {
        return;
    }
    let mut line = Vec::new();
    // A line still being written has no newline yet; it is read whole next time.
    while reader.read_until(b'\n', &mut line).is_ok_and(|n| n > 0) && line.ends_with(b"\n") {
        *offset += line.len() as u64;
        each(&line);
        line.clear();
    }
}
