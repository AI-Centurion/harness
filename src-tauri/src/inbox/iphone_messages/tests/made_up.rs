//! Made-up Messages and Contacts databases, with only the tables and columns Harness reads.

use std::path::PathBuf;

use rusqlite::{params, Connection};

/// Seconds since 1970 as Messages counts them: nanoseconds since 2001.
pub fn apple_date(unix_seconds: i64) -> i64 {
    (unix_seconds - 978_307_200) * 1_000_000_000
}

/// A folder of its own for one test.
pub fn folder() -> PathBuf {
    let folder = std::env::temp_dir().join(format!("harness-iphone-messages-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

pub struct MadeUpMessages {
    pub path: PathBuf,
    pub c: Connection,
}

/// A message to add; the rest of its columns as Messages leaves them for a plain text.
#[derive(Default)]
pub struct NewMessage<'a> {
    pub text: Option<&'a str>,
    pub attributed_body: Option<Vec<u8>>,
    pub from: &'a str,
    pub from_me: bool,
    pub sent_at: i64,
    pub item_type: i64,
    pub reaction: i64,
    pub has_attachments: bool,
}

impl MadeUpMessages {
    pub fn new() -> MadeUpMessages {
        let path = folder().join("chat.db");
        let c = Connection::open(&path).unwrap();
        c.execute_batch(
            "CREATE TABLE handle (ROWID INTEGER PRIMARY KEY, id TEXT NOT NULL);
             CREATE TABLE chat (ROWID INTEGER PRIMARY KEY, guid TEXT NOT NULL, display_name TEXT, style INTEGER);
             CREATE TABLE chat_handle_join (chat_id INTEGER, handle_id INTEGER);
             CREATE TABLE message (ROWID INTEGER PRIMARY KEY, guid TEXT NOT NULL, text TEXT, attributedBody BLOB, handle_id INTEGER DEFAULT 0,
                is_from_me INTEGER DEFAULT 0, is_read INTEGER DEFAULT 0, date INTEGER, item_type INTEGER DEFAULT 0,
                associated_message_type INTEGER DEFAULT 0, cache_has_attachments INTEGER DEFAULT 0, date_edited INTEGER DEFAULT 0);
             CREATE TABLE chat_message_join (chat_id INTEGER, message_id INTEGER);
             CREATE TABLE attachment (ROWID INTEGER PRIMARY KEY, filename TEXT, mime_type TEXT, transfer_name TEXT);
             CREATE TABLE message_attachment_join (message_id INTEGER, attachment_id INTEGER);",
        )
        .unwrap();
        MadeUpMessages { path, c }
    }

    fn handle(&self, id: &str) -> i64 {
        let known = self.c.query_row("SELECT ROWID FROM handle WHERE id = ?1", [id], |r| r.get(0));
        known.unwrap_or_else(|_| {
            self.c.execute("INSERT INTO handle (id) VALUES (?1)", [id]).unwrap();
            self.c.last_insert_rowid()
        })
    }

    /// A chat with the people at `handles`; a group when `group`.
    pub fn chat(&self, guid: &str, display_name: Option<&str>, group: bool, handles: &[&str]) -> i64 {
        self.c.execute("INSERT INTO chat (guid, display_name, style) VALUES (?1, ?2, ?3)", params![guid, display_name, if group { 43 } else { 45 }]).unwrap();
        let chat = self.c.last_insert_rowid();
        for h in handles {
            self.c.execute("INSERT INTO chat_handle_join VALUES (?1, ?2)", [chat, self.handle(h)]).unwrap();
        }
        chat
    }

    pub fn message(&self, chat: i64, m: NewMessage) -> i64 {
        let handle = if m.from.is_empty() { 0 } else { self.handle(m.from) };
        let guid = uuid::Uuid::new_v4().to_string();
        self.c
            .execute(
                "INSERT INTO message (guid, text, attributedBody, handle_id, is_from_me, date, item_type, associated_message_type, cache_has_attachments)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![guid, m.text, m.attributed_body, handle, m.from_me, apple_date(m.sent_at), m.item_type, m.reaction, m.has_attachments],
            )
            .unwrap();
        let row = self.c.last_insert_rowid();
        self.c.execute("INSERT INTO chat_message_join VALUES (?1, ?2)", [chat, row]).unwrap();
        row
    }

    pub fn attachment(&self, message: i64, path: &str, mime: &str, name: &str) {
        self.c.execute("INSERT INTO attachment (filename, mime_type, transfer_name) VALUES (?1, ?2, ?3)", [path, mime, name]).unwrap();
        self.c.execute("INSERT INTO message_attachment_join VALUES (?1, ?2)", [message, self.c.last_insert_rowid()]).unwrap();
    }
}

/// A Contacts database for one account, under `address_book`'s Sources folder, with `people` as (first name, last
/// name, phone number, email address).
pub fn made_up_contacts(address_book: &std::path::Path, people: &[(&str, &str, &str, &str)]) {
    let source = address_book.join("Sources/ABCD-1234");
    std::fs::create_dir_all(&source).unwrap();
    let c = Connection::open(source.join("AddressBook-v22.abcddb")).unwrap();
    c.execute_batch(
        "CREATE TABLE ZABCDRECORD (Z_PK INTEGER PRIMARY KEY, ZFIRSTNAME TEXT, ZLASTNAME TEXT, ZNICKNAME TEXT, ZORGANIZATION TEXT);
         CREATE TABLE ZABCDPHONENUMBER (Z_PK INTEGER PRIMARY KEY, ZOWNER INTEGER, ZFULLNUMBER TEXT);
         CREATE TABLE ZABCDEMAILADDRESS (Z_PK INTEGER PRIMARY KEY, ZOWNER INTEGER, ZADDRESS TEXT);",
    )
    .unwrap();
    for (first, last, number, email) in people {
        c.execute("INSERT INTO ZABCDRECORD (ZFIRSTNAME, ZLASTNAME) VALUES (?1, ?2)", [first, last]).unwrap();
        let owner = c.last_insert_rowid();
        c.execute("INSERT INTO ZABCDPHONENUMBER (ZOWNER, ZFULLNUMBER) VALUES (?1, ?2)", params![owner, number]).unwrap();
        c.execute("INSERT INTO ZABCDEMAILADDRESS (ZOWNER, ZADDRESS) VALUES (?1, ?2)", params![owner, email]).unwrap();
    }
}
