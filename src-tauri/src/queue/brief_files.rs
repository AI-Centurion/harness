//! Each item's brief file, the source files it names, and which items overlap.

use super::*;

pub(super) fn brief_dir(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(data_dir(app)?.join("queue-briefs"))
}

pub(crate) fn brief_path(app: &AppHandle, id: i64) -> Result<PathBuf, String> {
    Ok(brief_dir(app)?.join(format!("{id}.md")))
}

/// The brief's long text: its files and approach, in markdown. Empty before the triager has written one.
pub fn brief(app: &AppHandle, id: i64) -> String {
    brief_path(app, id)
        .and_then(|p| std::fs::read_to_string(p).map_err(|e| e.to_string()))
        .unwrap_or_default()
}

pub fn remove_brief(app: &AppHandle, id: i64) {
    if let Ok(p) = brief_path(app, id) {
        let _ = std::fs::remove_file(p);
    }
}

/// The files listed under a brief's `## Files`.
pub(super) fn brief_files(brief: &str) -> Vec<&str> {
    brief
        .split("## ")
        .find_map(|s| s.strip_prefix("Files\n"))
        .map(|s| s.lines().filter_map(|l| l.strip_prefix("- ")).collect())
        .unwrap_or_default()
}

/// The files listed in item `id`'s brief.
pub(super) fn files(app: &AppHandle, id: i64) -> Vec<String> {
    brief_files(&brief(app, id))
        .into_iter()
        .map(String::from)
        .collect()
}

/// Whether two briefs' file lines (`path (part, part)`) change the same part of a file: both name one path, and
/// either line names no parts or the two share one. A brief with no files overlaps nothing.
/// shortcut: parts are matched as text, so one function named two ways does not block; use a model call if that bites.
pub(super) fn same_part(a: &[String], b: &[String]) -> bool {
    let split = |l: &str| -> (String, Vec<String>) {
        let l = l.trim().trim_matches('`');
        match l.split_once(" (") {
            Some((path, rest)) => (
                path.trim().trim_matches('`').to_string(),
                rest.trim_end_matches(')')
                    .split(',')
                    .map(|p| p.trim().trim_matches('`').to_string())
                    .filter(|p| !p.is_empty())
                    .collect(),
            ),
            None => (l.to_string(), Vec::new()),
        }
    };
    a.iter().map(|l| split(l)).any(|(pa, xa)| {
        b.iter().map(|l| split(l)).any(|(pb, xb)| {
            pa == pb && (xa.is_empty() || xb.is_empty() || xa.iter().any(|x| xb.contains(x)))
        })
    })
}

/// Sets each queued item's `overlaps` to the running items whose briefs change the same part of a file, as
/// `to_start` decides it now; nothing about blocking is stored.
pub(super) fn fill_overlaps(app: &AppHandle, items: &mut [QueueItem]) {
    let working: Vec<(i64, Vec<String>)> = items
        .iter()
        .filter(|i| i.state == "working")
        .map(|i| (i.id, files(app, i.id)))
        .collect();
    if working.is_empty() {
        return;
    }
    for item in items.iter_mut().filter(|i| i.state == "queued") {
        let mine = files(app, item.id);
        item.overlaps = working
            .iter()
            .filter(|(_, f)| same_part(&mine, f))
            .map(|(id, _)| *id)
            .collect();
    }
}
