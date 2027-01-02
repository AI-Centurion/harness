//! File names from the phone, made safe to show and to keep: nothing in them can reach outside the service's folder.

use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

const LONGEST_NAME: usize = 120;
const LONGEST_EXTENSION: usize = 10;

/// `name` without folders, control characters or a leading dot; "file" when nothing is left.
pub fn safe_file_name(name: &str) -> String {
    let last = name.rsplit(['/', '\\']).next().unwrap_or_default();
    let cleaned: String = last
        .chars()
        .filter(|c| !c.is_control() && !matches!(c, ':' | '*' | '?' | '"' | '<' | '>' | '|'))
        .take(LONGEST_NAME)
        .collect();
    let trimmed = cleaned.trim().trim_start_matches('.').trim();
    if trimmed.is_empty() {
        "file".into()
    } else {
        trimmed.into()
    }
}

/// Where a message's file is kept: in `files_folder`, named by a hash of the conversation and message, with the
/// file's extension when it is a plain one.
pub fn kept_file_path(
    files_folder: &Path,
    conversation: &str,
    message_id: &str,
    file_name: &str,
) -> PathBuf {
    let hash: String = Sha256::digest(format!("{conversation}\n{message_id}"))
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let extension = file_name.rsplit_once('.').map(|(_, e)| e).filter(|e| {
        !e.is_empty()
            && e.len() <= LONGEST_EXTENSION
            && e.chars().all(|c| c.is_ascii_alphanumeric())
    });
    match extension {
        Some(extension) => files_folder.join(format!("{hash}.{}", extension.to_ascii_lowercase())),
        None => files_folder.join(hash),
    }
}
