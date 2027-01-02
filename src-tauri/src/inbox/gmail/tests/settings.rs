//! What Harness keeps about a Gmail account, and how far signing in to it is.

use std::sync::Mutex;

use serde_json::json;

use super::super::super::account::{with_state, Account};
use super::super::{last_progress, own_addresses, save_progress, set_tab_emails, tab_emails, Progress, TabEmails};
use super::{database, with_gmail, WILL};
use crate::db;

#[test]
fn which_emails_open_a_tab_is_kept() {
    let db = Mutex::new(database());
    assert_eq!(tab_emails(&db), Ok(TabEmails::Primary));
    set_tab_emails(&db, TabEmails::Inbox).unwrap();
    assert_eq!(tab_emails(&db), Ok(TabEmails::Inbox));
}

#[test]
fn how_far_the_inbox_is_with_a_mailbox_is_kept() {
    let c = database();
    assert!(last_progress(&c).unwrap().is_none());
    save_progress(&c, &Progress { address: WILL.into(), own_addresses: vec![WILL.into()], history_id: Some("10".into()) }).unwrap();
    let kept = last_progress(&c).unwrap().unwrap();
    assert_eq!((kept.address.as_str(), kept.history_id.as_deref()), (WILL, Some("10")));
    db::set_setting(&c, super::super::PROGRESS_KEY, "not JSON").unwrap();
    assert!(last_progress(&c).unwrap().is_none(), "an unreadable mark starts over");
}

#[test]
fn the_users_own_addresses_are_the_accounts_and_those_it_sends_from() {
    let answer = json!({ "sendAs": [{ "sendAsEmail": WILL }, { "sendAsEmail": "sales@acme.test" }] });
    let asked = with_gmail(|_| Ok(answer.clone()), |g| assert_eq!(own_addresses(g, WILL), Ok(vec![WILL.to_string(), "sales@acme.test".into()])));
    assert!(asked[0].contains("/settings/sendAs"), "{}", asked[0]);
}

#[test]
fn a_sign_in_that_was_cancelled_shows_nothing_more() {
    let mut account = Account::unlinked();
    let cancelled = account.begin("linking").unwrap();
    assert_eq!(account.begin("linking"), None, "one sign-in at a time");
    account.replace_run("unlinked");
    assert!(!account.show(cancelled, with_state("connected", None)));
    assert_eq!(account.status.state, "unlinked");
    let run = account.begin("linking").unwrap();
    assert!(account.show(run, with_state("connected", None)));
    assert_eq!(account.status.state, "connected");
}
