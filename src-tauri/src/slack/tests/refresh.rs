use std::sync::Mutex;

use super::super::message::Me;
use super::super::poll::{self, last_me, LAST_ME};
use crate::db::{self, NewSlackThread};

fn memory_db() -> crate::Db {
    Mutex::new(db::open(":memory:").unwrap())
}

fn add_thread(db: &crate::Db) -> i64 {
    let new = NewSlackThread { channel: "C1", channel_name: "billing", thread_ts: "1.0", in_thread: false, direct: false, permalink: "" };
    db::add_slack_thread(&db.lock().unwrap(), &new).unwrap()
}

#[test]
fn refreshing_a_tab_needs_the_tab_and_a_slack_sign_in() {
    let db = memory_db();
    assert!(poll::refresh(&db, 99).is_err());
    let id = add_thread(&db);
    assert_eq!(poll::refresh(&db, id), Err("Not signed in to Slack.".into()));
}

#[test]
fn catching_up_while_signed_out_reads_nothing() {
    let db = memory_db();
    let id = add_thread(&db);
    let thread = db::slack_thread(&db.lock().unwrap(), id).unwrap();
    assert_eq!(poll::catch_up_now(&db, "unused", &thread), Ok(()));
}

#[test]
fn catching_up_reuses_the_signed_in_users_groups_from_the_last_poll() {
    *LAST_ME.lock().unwrap() = Some(Me { id: "U0ME".into(), groups: vec!["S1".into()] });
    // No token is used: the groups come from the last poll rather than from Slack.
    let me = last_me("unused", "U0ME".into()).unwrap();
    assert_eq!((me.id.as_str(), me.groups), ("U0ME", vec!["S1".to_string()]));
}
