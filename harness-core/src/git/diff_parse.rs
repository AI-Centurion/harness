//! Parsing a unified diff into files and numbered lines.

use super::*;

/// One line of a diff as the front end draws it: `kind` is hunk, add, del or ctx; `old` and `new` are its line numbers
/// in the old and new file, missing where it has none.
#[derive(Serialize, Debug, PartialEq)]
pub struct DiffLine {
    pub(super) kind: &'static str,
    pub(super) text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) old: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) new: Option<u32>,
}

/// One file of a diff: `status` is "", added, deleted or renamed; `from` is its old path; `add` and `del` count its
/// added and removed lines, all of them; `left` counts the lines past the caps, counted but not drawn.
#[derive(Serialize, Debug, PartialEq)]
pub struct DiffFile {
    pub(super) path: String,
    pub(super) from: String,
    pub(super) status: &'static str,
    pub(super) binary: bool,
    pub(super) add: u32,
    pub(super) del: u32,
    pub(super) lines: Vec<DiffLine>,
    pub(super) left: u32,
}

/// The most lines a parse draws: `file` of each file and `total` in all; the rest count as each file's `left`.
#[derive(Clone, Copy)]
pub struct Caps {
    file: usize,
    total: usize,
}

pub(super) const FILE_LINES: usize = 500;
pub(super) const TOTAL_LINES: usize = 3000;
/// A pull request's view draws at most 500 lines of a file and 3000 in all, so a huge pull request cannot freeze the
/// window; the view loads a file's other lines when asked (`pull_request_file_diff`).
pub(super) const CAPPED: Caps = Caps {
    file: FILE_LINES,
    total: TOTAL_LINES,
};
/// No caps, for one file's whole diff.
pub(super) const WHOLE: Caps = Caps {
    file: usize::MAX,
    total: usize::MAX,
};

/// `parse_diff` of `text` as JSON, for a pull request's view.
pub fn files_value(text: &str) -> Value {
    serde_json::to_value(parse_diff(text)).unwrap_or_default()
}

/// The files of the unified diff `text`, with their lines numbered, as the front end draws them, within the view's caps.
pub fn parse_diff(text: &str) -> Vec<DiffFile> {
    parse_diff_within(text, CAPPED)
}

/// `parse_diff` with every line drawn.
pub fn parse_diff_whole(text: &str) -> Vec<DiffFile> {
    parse_diff_within(text, WHOLE)
}

/// The files of the unified diff `text`, with their lines numbered, drawing no more lines than `caps`.
// shortcut: paths git quotes (with tabs, quotes or non-ASCII) show as git wrote them.
pub(super) fn parse_diff_within(text: &str, caps: Caps) -> Vec<DiffFile> {
    let mut files: Vec<DiffFile> = Vec::new();
    let mut in_hunk = false;
    let (mut old_n, mut new_n) = (0, 0);
    let mut drawn = 0;
    for l in text.split('\n') {
        if l.starts_with("diff --git ") {
            let (from, path) = l
                .strip_prefix("diff --git a/")
                .and_then(|r| r.rsplit_once(" b/"))
                .unwrap_or((l, l));
            files.push(DiffFile {
                path: path.into(),
                from: from.into(),
                status: "",
                binary: false,
                add: 0,
                del: 0,
                lines: Vec::new(),
                left: 0,
            });
            in_hunk = false;
            continue;
        }
        let Some(f) = files.last_mut() else { continue };
        let line = if l.starts_with("@@") {
            (old_n, new_n) = hunk_start(l).unwrap_or((0, 0));
            in_hunk = true;
            DiffLine {
                kind: "hunk",
                text: l.into(),
                old: None,
                new: None,
            }
        } else if !in_hunk {
            header_line(f, l);
            continue;
        } else if let Some(line) = number_hunk_line(f, l, &mut old_n, &mut new_n) {
            line
        } else {
            continue;
        };
        if f.lines.len() < caps.file && drawn < caps.total {
            f.lines.push(line);
            drawn += 1;
        } else {
            f.left += 1;
        }
    }
    files
}

/// The added, removed or context line `l` of a hunk in `f`, numbered from `old_n` and `new_n`, which it advances, and
/// counted in `f`'s `add` and `del`.
pub(super) fn number_hunk_line(
    f: &mut DiffFile,
    l: &str,
    old_n: &mut u32,
    new_n: &mut u32,
) -> Option<DiffLine> {
    let text = l.to_string();
    match l.chars().next() {
        Some('+') => {
            f.add += 1;
            Some(DiffLine {
                kind: "add",
                text,
                old: None,
                new: Some(take_next(new_n)),
            })
        }
        Some('-') => {
            f.del += 1;
            Some(DiffLine {
                kind: "del",
                text,
                old: Some(take_next(old_n)),
                new: None,
            })
        }
        Some(' ') => Some(DiffLine {
            kind: "ctx",
            text,
            old: Some(take_next(old_n)),
            new: Some(take_next(new_n)),
        }),
        _ => None, // "\ No newline at end of file", and the empty string after the last newline.
    }
}

/// `n`, which then moves on to the next line's number.
pub(super) fn take_next(n: &mut u32) -> u32 {
    *n += 1;
    *n - 1
}

/// Applies one of a file's header lines, before its first hunk, to `f`.
pub(super) fn header_line(f: &mut DiffFile, l: &str) {
    if l.starts_with("new file") {
        f.status = "added";
    } else if l.starts_with("deleted file") {
        f.status = "deleted";
    } else if let Some(from) = l.strip_prefix("rename from ") {
        f.status = "renamed";
        f.from = from.into();
    } else if let Some(to) = l.strip_prefix("rename to ") {
        f.path = to.into();
    } else if l.starts_with("Binary files ") || l == "GIT binary patch" {
        f.binary = true;
    } else if let Some(from) = l.strip_prefix("--- a/") {
        f.from = from.into();
    } else if let Some(to) = l.strip_prefix("+++ b/") {
        f.path = to.into();
    }
}

/// The old and new start lines of a hunk header `@@ -o[,c] +n...`, or None if it is not one.
pub(super) fn hunk_start(l: &str) -> Option<(u32, u32)> {
    let digits = |s: &str| s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len());
    let rest = l.strip_prefix("@@ -")?;
    let (old, rest) = rest.split_at(digits(rest));
    let rest = match rest.strip_prefix(',') {
        Some(r) if digits(r) > 0 => r.split_at(digits(r)).1,
        _ => rest,
    };
    let rest = rest.strip_prefix(" +")?;
    let new = &rest[..digits(rest)];
    Some((old.parse().ok()?, new.parse().ok()?))
}
