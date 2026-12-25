//! The images a line of the inbox names, sent to the runner whole before that line, so its worker can Read them there
//! (github-runner/images.js puts the runner's path in place of this Mac's). Only a file directly inside the attachments
//! folder goes; any other path in a message stays as it is and nothing is sent for it.

use std::path::Path;

use serde_json::json;

use super::files::{read_from, Held, CHUNK};
use super::*;

/// The file names of the images in the attachments folder that `line` of the inbox names, each once. `folder` is that
/// folder's path as JSON writes it, so it matches inside the line's strings.
pub(super) fn named(line: &str, folder: &str) -> Vec<String> {
    let prefix = format!("{folder}/");
    let mut names = Vec::new();
    for (at, _) in line.match_indices(&prefix) {
        let name: String = line[at + prefix.len()..].chars().take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.')).collect();
        if is_plain_name(&name) && !names.contains(&name) {
            names.push(name);
        }
    }
    names
}

/// A `<name>.<extension>` with nothing that could reach outside a folder: no slash, and a single dot.
pub(super) fn is_plain_name(name: &str) -> bool {
    let is_part = |part: &str| !part.is_empty() && part.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'));
    name.split_once('.').is_some_and(|(stem, extension)| is_part(stem) && is_part(extension))
}

/// The next message about the images waiting to be sent, from the attachments folder `folder`: more of the first, or why
/// it cannot be sent. None once the runner has all of them.
pub(super) fn next(folder: &Path, has: &mut Held) -> Option<Msg> {
    while let Some(name) = has.waiting.front().cloned() {
        let at = has.images.get(&name).copied().unwrap_or(0);
        match part(&folder.join(&name), at) {
            Ok(Some(bytes)) => {
                has.images.insert(name.clone(), at + bytes.len() as u64);
                return Some(Msg::new(json!({ "op": "append", "file": "image", "name": name, "at": at }), bytes));
            }
            Ok(None) => drop(has.waiting.pop_front()),
            Err(reason) => {
                has.waiting.pop_front();
                return Some(Msg::new(json!({ "op": "image failed", "name": name, "reason": reason }), []));
            }
        }
    }
    None
}

/// Up to `CHUNK` bytes of the image at `path` from `at`; None once there are no more; or why it cannot be sent.
fn part(path: &Path, at: u64) -> Result<Option<Vec<u8>>, &'static str> {
    // Not followed: a link in the folder could point anywhere.
    let file = std::fs::symlink_metadata(path).ok().filter(|m| m.is_file()).ok_or("It is no longer on the Mac.")?;
    if file.len() > crate::attachments::MAX as u64 {
        return Err("It is larger than 10 MB.");
    }
    if file.len() == 0 {
        return Err("The file is empty.");
    }
    if at >= file.len() {
        return Ok(None);
    }
    read_from(path, at, CHUNK as u64).map(Some).ok_or("It could not be read.")
}
