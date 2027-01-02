//! Why the Messages database could not be read, told apart so the settings page can say what to do.

/// Why the database could not be read.
#[derive(Debug, PartialEq)]
pub enum OpenError {
    /// macOS refuses: Harness has no Full Disk Access.
    NoPermission,
    /// Messages has never been used on this Mac.
    NoDatabase,
    Other(String),
}

impl OpenError {
    pub fn to_text(&self) -> String {
        match self {
            OpenError::NoPermission => "Harness needs Full Disk Access to read your messages.".into(),
            OpenError::NoDatabase => "Messages has no chats on this Mac. Sign in to Messages with your Apple Account first.".into(),
            OpenError::Other(e) => format!("Could not read Messages' chats: {e}"),
        }
    }
}

impl From<rusqlite::Error> for OpenError {
    fn from(e: rusqlite::Error) -> OpenError {
        OpenError::Other(e.to_string())
    }
}
