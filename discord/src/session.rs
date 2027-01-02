//! The sign-in: the account's token, kept in the helper's folder in a file only the user can read, as the other
//! helpers keep theirs. Disconnecting erases it.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::private_files;

/// The account's token. It is never printed: Debug shows that it is hidden, and nothing formats it but the
/// Authorization header and the gateway's identify.
#[derive(Clone, Serialize, Deserialize, PartialEq)]
#[serde(transparent)]
pub struct Token(String);

impl Token {
    /// A token as Discord's web page gives it; None when it is empty or could not be a header.
    pub fn new(token: &str) -> Option<Token> {
        let token = token.trim();
        let fits = !token.is_empty() && token.len() < 512 && token.chars().all(|c| c.is_ascii_graphic());
        fits.then(|| Token(token.into()))
    }

    pub fn secret(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for Token {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Token(hidden)")
    }
}

#[derive(Serialize, Deserialize, Debug, PartialEq, Clone)]
pub struct Session {
    pub token: Token,
    /// The account's user ID.
    pub user: String,
}

pub struct SessionFile(PathBuf);

impl SessionFile {
    pub fn in_folder(folder: &Path) -> SessionFile {
        SessionFile(folder.join("session.json"))
    }

    /// The saved sign-in, or None when there is none.
    pub fn read(&self) -> Result<Option<Session>, String> {
        match std::fs::read(&self.0) {
            Ok(bytes) => serde_json::from_slice(&bytes).map(Some).map_err(|_| "The saved Discord sign-in is unreadable.".to_string()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(format!("Could not read the saved Discord sign-in: {e}")),
        }
    }

    pub fn save(&self, session: &Session) -> Result<(), String> {
        let bytes = serde_json::to_vec(session).map_err(|e| e.to_string())?;
        private_files::write(&self.0, &bytes).map_err(|e| format!("Could not save the Discord sign-in: {e}"))
    }

    pub fn erase(&self) {
        private_files::remove_if_present(&self.0);
    }
}
