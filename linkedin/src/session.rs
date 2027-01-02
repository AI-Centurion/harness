//! The session, kept in the helper's folder, readable by the user only: it grants full access to the account. Its
//! cookies are never logged.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::private_files;

const FILE_NAME: &str = "linkedin-session.json";

#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Session {
    /// `li_at` and `JSESSIONID`, from Harness's sign-in window, as LinkedIn last set them.
    pub cookies: BTreeMap<String, String>,
    /// The member's profile URN, which names their inbox and their own messages.
    pub profile: String,
    /// The member's name, shown in Harness's settings.
    pub account_name: String,
    /// For each conversation, when its newest message given to Harness was sent, in milliseconds since 1970.
    pub newest_given: BTreeMap<String, i64>,
    /// Whether the older messages of the first sync have been given.
    pub history_given: bool,
}

fn file(folder: &Path) -> PathBuf {
    folder.join(FILE_NAME)
}

impl Session {
    /// The saved session; None when there is none, and an error when it cannot be read.
    pub fn load(folder: &Path) -> Result<Option<Session>, String> {
        match std::fs::read(file(folder)) {
            Ok(bytes) => serde_json::from_slice(&bytes)
                .map(Some)
                .map_err(|_| "the saved LinkedIn session is not valid".into()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(format!("could not read the saved LinkedIn session: {e}")),
        }
    }

    pub fn save(&self, folder: &Path) {
        let written = serde_json::to_vec(self)
            .map_err(|e| e.to_string())
            .and_then(|bytes| {
                private_files::write(&file(folder), &bytes).map_err(|e| e.to_string())
            });
        if let Err(e) = written {
            log::error!("could not save the LinkedIn session: {e}");
        }
    }

    pub fn delete(folder: &Path) {
        private_files::remove_if_present(&file(folder));
    }
}
