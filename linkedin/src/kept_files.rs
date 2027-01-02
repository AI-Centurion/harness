//! Where downloaded files are kept: named by a hash, so nothing a sender chose can reach outside the helper's folder.
//! Harness opens a kept file under the message's own name and type.

use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

/// Where a message's file is kept: in `files_folder`, named by a hash of the conversation and message.
pub fn kept_file_path(files_folder: &Path, conversation: &str, message_id: &str) -> PathBuf {
    let hash: String = Sha256::digest(format!("{conversation}\n{message_id}"))
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    files_folder.join(hash)
}
