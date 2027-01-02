//! The reader against made-up Messages databases.

mod made_up;

use std::path::Path;

use rusqlite::Connection;

use super::super::store::{self, Message};
use super::contacts::ContactNames;
use super::database::{MessagesDatabase, OpenError};
use super::message_text::tests::attributed_body;
use super::sync::{look, EditsSeen, Progress};
use super::{attachments, ID};
use made_up::{folder, made_up_contacts, MadeUpMessages, NewMessage};

const NOW: i64 = 1_767_225_600;
const MARIA: &str = "+447700900111";
const TOM: &str = "tom@example.com";

fn inbox() -> Connection {
    let c = crate::db::open(":memory:").unwrap();
    store::create_tables(&c).unwrap();
    c
}

/// Reads the made-up database into `inbox` once, from `progress`.
fn read(inbox: &Connection, messages: &MadeUpMessages, names: &ContactNames, progress: Option<Progress>, edits_seen: &mut EditsSeen) -> Progress {
    let database = MessagesDatabase::open(&messages.path).unwrap();
    let (updates, progress) = look(&database, names, progress, edits_seen, NOW).unwrap();
    updates.iter().for_each(|u| store::save(inbox, ID, u).unwrap());
    progress
}

fn text(m: &str, sent_at: i64) -> NewMessage<'_> {
    NewMessage { text: Some(m), from: MARIA, sent_at, ..NewMessage::default() }
}

/// Each conversation's name, whether it is a group, and its messages' texts, the newest conversation first.
fn shown(inbox: &Connection) -> Vec<(String, bool, Vec<String>)> {
    let conversations = store::conversations(inbox).unwrap();
    conversations.into_iter().map(|v| (v.name, v.group, store::messages(inbox, v.id, 300).unwrap().into_iter().map(|m| m.text).collect())).collect()
}

fn names() -> ContactNames {
    let address_book = folder();
    made_up_contacts(&address_book, &[("Maria", "Smith", "07700 900111", "maria@example.com"), ("Ben", "", "+1 (415) 555-0100", "ben@example.com")]);
    ContactNames::read(&address_book)
}

#[test]
fn one_to_one_chats_and_groups_come_in_with_the_names_of_contacts() {
    let messages = MadeUpMessages::new();
    let maria = messages.chat("iMessage;-;+447700900111", None, false, &[MARIA]);
    let tom = messages.chat("iMessage;-;tom@example.com", None, false, &[TOM]);
    let named = messages.chat("iMessage;+;chat1", Some("Oak Street"), true, &[MARIA, "+14155550100"]);
    let unnamed = messages.chat("iMessage;+;chat2", None, true, &[MARIA, "+14155550100", TOM]);
    messages.message(maria, text("Morning!", NOW - 500));
    messages.message(maria, NewMessage { text: Some("Hi Maria"), from: MARIA, from_me: true, sent_at: NOW - 400, ..NewMessage::default() });
    messages.message(tom, NewMessage { text: Some("Lunch?"), from: TOM, sent_at: NOW - 300, ..NewMessage::default() });
    messages.message(named, NewMessage { text: Some("Plans attached"), from: "+14155550100", sent_at: NOW - 200, ..NewMessage::default() });
    messages.message(unnamed, text("Who's in?", NOW - 100));
    let inbox = inbox();
    read(&inbox, &messages, &names(), None, &mut EditsSeen::default());
    assert_eq!(
        shown(&inbox),
        [
            ("Maria Smith, tom@example.com, Ben".to_string(), true, vec!["Who's in?".to_string()]),
            ("Oak Street".into(), true, vec!["Plans attached".into()]),
            (TOM.into(), false, vec!["Lunch?".into()]),
            ("Maria Smith".into(), false, vec!["Morning!".into(), "Hi Maria".into()]),
        ]
    );
    let group = store::conversations(&inbox).unwrap().into_iter().find(|v| v.name == "Oak Street").unwrap();
    assert_eq!(store::messages(&inbox, group.id, 1).unwrap()[0].sender, "Ben");
    let maria = store::conversations(&inbox).unwrap().into_iter().find(|v| v.name == "Maria Smith").unwrap();
    assert_eq!(maria.number.as_deref(), Some(MARIA), "so the person can be saved as a contact");
}

#[test]
fn text_kept_only_in_the_attributed_body_is_read_and_reactions_and_group_events_are_left_out() {
    let messages = MadeUpMessages::new();
    let chat = messages.chat("iMessage;-;+447700900111", None, false, &[MARIA]);
    messages.message(chat, NewMessage { attributed_body: Some(attributed_body("Only in the body", &[16])), from: MARIA, sent_at: NOW - 30, ..NewMessage::default() });
    messages.message(chat, NewMessage { text: Some("Loved “Only in the body”"), from: MARIA, sent_at: NOW - 20, reaction: 2000, ..NewMessage::default() });
    messages.message(chat, NewMessage { text: None, from: MARIA, sent_at: NOW - 10, item_type: 2, ..NewMessage::default() });
    let inbox = inbox();
    read(&inbox, &messages, &ContactNames::default(), None, &mut EditsSeen::default());
    assert_eq!(shown(&inbox), [(MARIA.to_string(), false, vec!["Only in the body".to_string()])]);
}

#[test]
fn older_messages_come_in_a_page_at_a_time_until_a_year_back_and_open_no_tab() {
    let messages = MadeUpMessages::new();
    let chat = messages.chat("iMessage;-;+447700900111", None, false, &[MARIA]);
    messages.message(chat, text("too old", NOW - 400 * 24 * 60 * 60));
    let t = messages.c.unchecked_transaction().unwrap();
    for i in 0..1100 {
        messages.message(chat, text(&format!("old {i}"), NOW - 100_000 + i));
    }
    t.commit().unwrap();
    let (inbox, mut edits_seen) = (inbox(), EditsSeen::default());
    let count = |inbox: &Connection| store::messages(inbox, store::conversations(inbox).unwrap()[0].id, 5000).unwrap().len();
    let mut progress = read(&inbox, &messages, &ContactNames::default(), None, &mut edits_seen);
    assert_eq!((count(&inbox), progress.history_done), (500, false));
    progress = read(&inbox, &messages, &ContactNames::default(), Some(progress), &mut edits_seen);
    assert_eq!((count(&inbox), progress.history_done), (1000, false));
    progress = read(&inbox, &messages, &ContactNames::default(), Some(progress), &mut edits_seen);
    assert_eq!((count(&inbox), progress.history_done), (1100, true), "the message from over a year ago is left out");
    assert_eq!(store::conversations(&inbox).unwrap()[0].tab_opened_at, None);
}

#[test]
fn a_new_message_opens_a_tab_and_the_users_own_reply_shows_once() {
    let messages = MadeUpMessages::new();
    let chat = messages.chat("iMessage;-;+447700900111", None, false, &[MARIA]);
    messages.message(chat, text("Earlier", NOW - 100));
    let (inbox, mut edits_seen) = (inbox(), EditsSeen::default());
    let progress = read(&inbox, &messages, &ContactNames::default(), None, &mut edits_seen);
    messages.message(chat, NewMessage { text: Some("My reply"), from: MARIA, from_me: true, sent_at: NOW - 50, ..NewMessage::default() });
    let progress = read(&inbox, &messages, &ContactNames::default(), Some(progress), &mut edits_seen);
    assert_eq!(store::conversations(&inbox).unwrap()[0].tab_opened_at, None, "the user's own message opens no tab");
    messages.message(chat, text("Thanks!", NOW - 10));
    let progress = read(&inbox, &messages, &ContactNames::default(), Some(progress), &mut edits_seen);
    read(&inbox, &messages, &ContactNames::default(), Some(progress), &mut edits_seen);
    assert_eq!(shown(&inbox)[0].2, ["Earlier", "My reply", "Thanks!"]);
    assert!(store::conversations(&inbox).unwrap()[0].tab_opened_at.is_some());
}

#[test]
fn an_edited_message_changes_once_and_an_unsent_one_shows_as_deleted() {
    let messages = MadeUpMessages::new();
    let chat = messages.chat("iMessage;-;+447700900111", None, false, &[MARIA]);
    let edited = messages.message(chat, text("See you at 5", NOW - 100));
    let unsent = messages.message(chat, text("Oops", NOW - 50));
    let (inbox, mut edits_seen) = (inbox(), EditsSeen::default());
    let progress = read(&inbox, &messages, &ContactNames::default(), None, &mut edits_seen);
    messages.c.execute("UPDATE message SET text = 'See you at 6', date_edited = 1 WHERE ROWID = ?1", [edited]).unwrap();
    messages.c.execute("UPDATE message SET text = NULL, date_edited = 2 WHERE ROWID = ?1", [unsent]).unwrap();
    let progress = read(&inbox, &messages, &ContactNames::default(), Some(progress), &mut edits_seen);
    let saved = || store::messages(&inbox, store::conversations(&inbox).unwrap()[0].id, 10).unwrap();
    let state = |m: &Message| (m.text.clone(), m.edited, m.deleted);
    assert_eq!(saved().iter().map(state).collect::<Vec<_>>(), [("See you at 6".into(), true, false), (String::new(), false, true)]);
    inbox.execute("UPDATE inbox_messages SET edited = 0", []).unwrap();
    read(&inbox, &messages, &ContactNames::default(), Some(progress), &mut edits_seen);
    assert!(!saved()[0].edited, "an edit is brought in once");
}

#[test]
fn a_photo_is_copied_from_where_messages_keeps_it_and_a_file_in_icloud_says_so() {
    let home = folder();
    std::fs::create_dir_all(home.join("Library/Messages/Attachments/ab")).unwrap();
    std::fs::write(home.join("Library/Messages/Attachments/ab/IMG_0001.png"), b"photo").unwrap();
    let messages = MadeUpMessages::new();
    let chat = messages.chat("iMessage;+;chat1", Some("Oak Street"), true, &[MARIA]);
    let photo = messages.message(chat, NewMessage { text: Some("\u{fffc}Look"), from: MARIA, sent_at: NOW - 20, has_attachments: true, ..NewMessage::default() });
    messages.attachment(photo, "~/Library/Messages/Attachments/ab/IMG_0001.png", "image/png", "IMG_0001.png");
    let in_icloud = messages.message(chat, NewMessage { from: MARIA, sent_at: NOW - 10, has_attachments: true, ..NewMessage::default() });
    messages.attachment(in_icloud, "~/Library/Messages/Attachments/cd/Lease.pdf", "application/pdf", "Lease.pdf");
    let inbox = inbox();
    read(&inbox, &messages, &ContactNames::default(), None, &mut EditsSeen::default());
    let saved = store::messages(&inbox, store::conversations(&inbox).unwrap()[0].id, 10).unwrap();
    assert_eq!(saved.iter().map(|m| (m.kind.as_str(), m.text.as_str(), m.file_name.as_str())).collect::<Vec<_>>(), [("text", "Look", ""), ("image", "", "IMG_0001.png"), ("document", "", "Lease.pdf")]);
    let copies = folder();
    let opened = attachments::open(&saved[1], &home, &copies).unwrap();
    assert_eq!((std::fs::read(&opened.path).unwrap(), opened.mime.as_str()), (b"photo".to_vec(), "image/png"));
    assert!(opened.path.starts_with(&copies), "nothing is written beside Messages' file");
    let missing = attachments::open(&saved[2], &home, &copies).err().unwrap();
    assert!(missing.contains("iCloud"), "{missing}");
}

#[test]
fn no_database_and_no_permission_are_told_apart() {
    assert_eq!(MessagesDatabase::open(&folder().join("chat.db")).err(), Some(OpenError::NoDatabase));
    let messages = MadeUpMessages::new();
    std::fs::set_permissions(&messages.path, std::os::unix::fs::PermissionsExt::from_mode(0o000)).unwrap();
    // A user who may read any file, such as root, can still open it.
    if std::fs::File::open(&messages.path).is_err() {
        assert_eq!(MessagesDatabase::open(&messages.path).err(), Some(OpenError::NoPermission));
    }
    let not_a_database = folder().join("chat.db");
    std::fs::write(&not_a_database, b"not a database").unwrap();
    assert!(matches!(MessagesDatabase::open(&not_a_database).err(), Some(OpenError::Other(_))));
}

#[test]
fn the_database_is_never_written_to() {
    let messages = MadeUpMessages::new();
    let chat = messages.chat("iMessage;-;+447700900111", None, false, &[MARIA]);
    messages.message(chat, text("Hi", NOW - 10));
    let before = std::fs::read(&messages.path).unwrap();
    std::fs::set_permissions(&messages.path, std::os::unix::fs::PermissionsExt::from_mode(0o444)).unwrap();
    read(&inbox(), &messages, &ContactNames::default(), None, &mut EditsSeen::default());
    assert_eq!(std::fs::read(Path::new(&messages.path)).unwrap(), before);
}
