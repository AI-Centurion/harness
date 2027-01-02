//! Reading an email's attached files, and sending.

use std::sync::Mutex;

use serde_json::json;

use super::super::emails::{mark_read, sending};
use super::super::attachments;
use super::{database, email, encoded, with_gmail};
use crate::google::api::CallError;

#[test]
fn a_small_file_comes_with_its_email() {
    let mut with_file = email("m", &[], 1);
    with_file["payload"]["parts"][1]["body"] = json!({ "data": encoded("a small file") });
    let asked = with_gmail(|_| Ok(with_file.clone()), |g| assert_eq!(attachments::read(g, "m", "1"), Ok(b"a small file".to_vec())));
    assert_eq!(asked.len(), 1);
}

#[test]
fn a_file_the_email_no_longer_has_says_so() {
    let gone = Err(CallError::Other("The email no longer has this file.".into()));
    let mut without_id = email("m", &[], 1);
    with_gmail(|_| Ok(without_id.clone()), |g| assert_eq!(attachments::read(g, "m", "9"), gone));
    without_id["payload"]["parts"][1]["body"] = json!({ "size": 9 });
    with_gmail(|_| Ok(without_id.clone()), |g| assert_eq!(attachments::read(g, "m", "1"), gone));
}

#[test]
fn a_reply_is_sent_encoded_in_its_thread() {
    assert_eq!(sending("To: maria@oak.test\r\n\r\nYes", "thread"), Ok(json!({ "raw": encoded("To: maria@oak.test\r\n\r\nYes"), "threadId": "thread" })));
}

#[test]
fn reading_an_email_while_signed_out_says_where_to_connect() {
    assert!(mark_read(&Mutex::new(database()), &[]).unwrap_err().starts_with("Gmail is not connected."));
}
