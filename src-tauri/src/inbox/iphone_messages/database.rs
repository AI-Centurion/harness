//! The Messages app's database, `~/Library/Messages/chat.db`, opened read-only: Harness never writes to it. macOS lets
//! Harness read it only with Full Disk Access.

use std::io::ErrorKind;
use std::path::Path;

use rusqlite::{Connection, OpenFlags, Row};

use super::message_text::text_of;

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

/// One message as the database has it.
#[derive(Debug, Clone)]
pub struct MessageRow {
    pub row: i64,
    pub guid: String,
    pub text: String,
    pub from_me: bool,
    pub read: bool,
    /// Seconds since 1970.
    pub sent_at: i64,
    /// The phone number or email address of the other person: the sender, or for the user's own message in a one-to-one
    /// chat the person it went to.
    pub handle: String,
    pub chat: i64,
    pub has_attachments: bool,
    /// When it was last edited or unsent, in the database's own count; 0 when never.
    pub edited_at: i64,
}

pub struct Chat {
    pub guid: String,
    pub display_name: String,
    pub group: bool,
    /// The phone numbers and email addresses of the other people in it.
    pub handles: Vec<String>,
}

pub struct Attachment {
    /// Where the file is, often starting with `~`.
    pub path: String,
    pub mime: String,
    pub file_name: String,
}

pub struct MessagesDatabase {
    connection: Connection,
    /// Whether this macOS records edits, so the column is there.
    has_edits: bool,
}

/// What the message queries read, with `{edited}` for the edit column.
const MESSAGES: &str = "SELECT m.ROWID, m.guid, m.text, m.attributedBody, m.is_from_me, m.is_read, m.date, COALESCE(h.id, ''), j.chat_id,
        m.cache_has_attachments, {edited}
    FROM message m JOIN chat_message_join j ON j.message_id = m.ROWID LEFT JOIN handle h ON h.ROWID = m.handle_id";
/// Reactions and group events (renames, people added or leaving) are left out.
const SHOWN: &str = "m.item_type = 0 AND COALESCE(m.associated_message_type, 0) = 0";

/// Dates in the database count from 2001, in nanoseconds on current macOS and in seconds on old ones.
pub fn unix_seconds(apple: i64) -> i64 {
    const FROM_1970_TO_2001: i64 = 978_307_200;
    let seconds = if apple.abs() > 100_000_000_000 { apple / 1_000_000_000 } else { apple };
    seconds + FROM_1970_TO_2001
}

impl MessagesDatabase {
    pub fn open(path: &Path) -> Result<MessagesDatabase, OpenError> {
        // SQLite would say only that it cannot open the file, so the file is tried first.
        match std::fs::File::open(path) {
            Err(e) if e.kind() == ErrorKind::NotFound => return Err(OpenError::NoDatabase),
            Err(e) if e.kind() == ErrorKind::PermissionDenied => return Err(OpenError::NoPermission),
            Err(e) => return Err(OpenError::Other(e.to_string())),
            Ok(_) => {}
        }
        let connection = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX)?;
        let has_edits = connection.prepare("SELECT date_edited FROM message LIMIT 0").is_ok();
        let database = MessagesDatabase { connection, has_edits };
        database.newest_row()?;
        Ok(database)
    }

    pub fn newest_row(&self) -> Result<i64, OpenError> {
        Ok(self.connection.query_row("SELECT COALESCE(MAX(ROWID), 0) FROM message", [], |r| r.get(0))?)
    }

    fn messages(&self, condition: &str, order: &str, values: &[i64]) -> Result<Vec<MessageRow>, OpenError> {
        let edited = if self.has_edits { "COALESCE(m.date_edited, 0)" } else { "0" };
        let sql = format!("{} WHERE {SHOWN} AND {condition} ORDER BY m.ROWID {order} LIMIT ?{}", MESSAGES.replace("{edited}", edited), values.len());
        let mut query = self.connection.prepare(&sql)?;
        let rows = query.query_map(rusqlite::params_from_iter(values), message_row)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Up to `limit` messages after the row `after`, the oldest first.
    pub fn messages_after(&self, after: i64, limit: i64) -> Result<Vec<MessageRow>, OpenError> {
        self.messages("m.ROWID > ?1", "ASC", &[after, limit])
    }

    /// Up to `limit` messages before the row `before`, the newest first.
    pub fn messages_before(&self, before: i64, limit: i64) -> Result<Vec<MessageRow>, OpenError> {
        self.messages("m.ROWID < ?1", "DESC", &[before, limit])
    }

    /// The messages from the row `after` on that were edited or unsent.
    pub fn edited_after(&self, after: i64) -> Result<Vec<MessageRow>, OpenError> {
        if !self.has_edits {
            return Ok(Vec::new());
        }
        self.messages("m.ROWID > ?1 AND m.date_edited > 0", "ASC", &[after, i64::MAX])
    }

    pub fn chat(&self, id: i64) -> Result<Chat, OpenError> {
        let (guid, display_name, style): (String, String, i64) =
            self.connection.query_row("SELECT guid, COALESCE(display_name, ''), style FROM chat WHERE ROWID = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
        let mut query = self.connection.prepare("SELECT h.id FROM chat_handle_join j JOIN handle h ON h.ROWID = j.handle_id WHERE j.chat_id = ?1 ORDER BY h.ROWID")?;
        let handles = query.query_map([id], |r| r.get(0))?.collect::<Result<_, _>>()?;
        // 43 is a group's style, 45 a one-to-one chat's.
        Ok(Chat { guid, display_name, group: style == 43, handles })
    }

    /// The message's photos and files. Link previews are left out.
    pub fn attachments(&self, message: i64) -> Result<Vec<Attachment>, OpenError> {
        let mut query = self.connection.prepare(
            "SELECT COALESCE(a.filename, ''), COALESCE(a.mime_type, ''), COALESCE(a.transfer_name, '')
             FROM message_attachment_join j JOIN attachment a ON a.ROWID = j.attachment_id
             WHERE j.message_id = ?1 AND COALESCE(a.filename, '') NOT LIKE '%.pluginPayloadAttachment'
             ORDER BY a.ROWID",
        )?;
        let rows = query.query_map([message], |r| Ok(Attachment { path: r.get(0)?, mime: r.get(1)?, file_name: r.get(2)? }))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }
}

fn message_row(r: &Row) -> rusqlite::Result<MessageRow> {
    Ok(MessageRow {
        row: r.get(0)?,
        guid: r.get(1)?,
        text: text_of(r.get(2)?, r.get(3)?),
        from_me: r.get(4)?,
        read: r.get(5)?,
        sent_at: unix_seconds(r.get(6)?),
        handle: r.get(7)?,
        chat: r.get(8)?,
        has_attachments: r.get(9)?,
        edited_at: r.get(10)?,
    })
}
