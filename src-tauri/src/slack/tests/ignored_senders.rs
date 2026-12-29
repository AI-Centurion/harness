use serde_json::{json, Value};

use super::super::ignore::{add_sender_of_tab, first_caller, is_one_to_one, other_user};
use super::super::ignored_senders::{self, sent_by_any, IgnoredSender};
use super::super::search::Hit;
use super::super::store::{self, Workspace};
use crate::db::{self, NewSlackThread, SlackMessage};

fn sender(user_id: &str, name: &str) -> IgnoredSender {
    IgnoredSender { user_id: user_id.into(), name: name.into() }
}

fn hit(direct: bool, raw: Value) -> Hit {
    Hit { channel: "D1".into(), channel_name: "Google Calendar".into(), direct, ts: "1.0".into(), thread_ts: "1.0".into(), in_thread: false, permalink: String::new(), raw }
}

fn workspace(team_id: &str) -> Workspace {
    Workspace { team_id: team_id.into(), team: "Acme".into(), url: String::new(), user_id: "U1".into(), user: "will".into(), expires_at: 0, scopes: vec![] }
}

#[test]
fn a_sender_is_ignored_once_and_only_in_its_workspace() {
    let c = db::open(":memory:").unwrap();
    assert!(store::stop_ignoring(&c, "UCAL").is_err(), "signed out, there is no workspace to stop ignoring in");
    store::save(&c, &workspace("T1")).unwrap();
    ignored_senders::add(&c, "T1", sender("UCAL", "Google Calendar")).unwrap();
    let both = ignored_senders::add(&c, "T1", sender("UBOB", "bob")).unwrap();
    assert_eq!(ignored_senders::add(&c, "T1", sender("UCAL", "Google Calendar")).unwrap().len(), 2);
    assert_eq!(store::status(&c).unwrap().ignored_senders, both);
    assert_eq!(store::stop_ignoring(&c, "UBOB").unwrap(), vec![sender("UCAL", "Google Calendar")]);
    store::save(&c, &workspace("T2")).unwrap();
    assert_eq!(store::status(&c).unwrap().ignored_senders, vec![], "another workspace's IDs mean other people");
    store::clear(&c).unwrap();
    assert_eq!(store::status(&c).unwrap().ignored_senders, vec![]);
}

#[test]
fn a_hit_is_ignored_by_its_sender_or_by_whom_its_direct_message_is_with() {
    let ignored = [sender("UCAL", "Google Calendar")];
    assert!(sent_by_any(&hit(false, json!({ "user": "UCAL" })), &ignored));
    assert!(sent_by_any(&hit(true, json!({ "bot_id": "B1", "channel": { "user": "UCAL" } })), &ignored), "an app's message can carry only a bot_id");
    assert!(!sent_by_any(&hit(false, json!({ "user": "UBOB", "channel": { "user": "UCAL" } })), &ignored), "outside a direct message only the sender counts");
    assert!(!sent_by_any(&hit(true, json!({ "user": "UBOB", "channel": { "user": "UANN" } })), &ignored));
    assert!(!sent_by_any(&hit(true, json!({})), &ignored));
}

fn message(user: &str, name: &str, mention: bool) -> SlackMessage {
    SlackMessage { ts: "1.0".into(), user: user.into(), name: name.into(), text: "hi".into(), mention, files: vec![], forwarded: vec![] }
}

#[test]
fn a_channel_tab_offers_the_sender_of_its_first_message_that_calls_on_the_user() {
    let messages = [message("UANN", "ann", false), message("", "A bot", true), message("UBOB", "bob", true), message("UCY", "cy", true)];
    assert_eq!(first_caller(&messages, "U1"), Some(sender("UBOB", "bob")));
    assert_eq!(first_caller(&[message("U1", "will", true)], "U1"), None);
}

#[test]
fn only_a_direct_message_with_one_app_or_person_is_one_to_one() {
    let c = db::open(":memory:").unwrap();
    let tab = |channel: &str, direct: bool| {
        let new = NewSlackThread { channel, channel_name: "x", thread_ts: "1.0", in_thread: false, direct, permalink: "" };
        let id = db::add_slack_thread(&c, &new).unwrap();
        is_one_to_one(&db::slack_thread(&c, id).unwrap())
    };
    assert!(tab("D1", true));
    assert!(!tab("G1", true), "a group message");
    assert!(!tab("C1", false));
}

fn signed_in_db() -> crate::Db {
    let c = db::open(":memory:").unwrap();
    store::save(&c, &workspace("T1")).unwrap();
    std::sync::Mutex::new(c)
}

fn add_tab(db: &crate::Db, channel: &str, name: &str, direct: bool, messages: &[SlackMessage]) -> i64 {
    let c = db.lock().unwrap();
    let id = db::add_slack_thread(&c, &NewSlackThread { channel, channel_name: name, thread_ts: "1.0", in_thread: false, direct, permalink: "" }).unwrap();
    db::add_slack_messages(&c, id, "U1", messages).unwrap();
    id
}

fn ignored(db: &crate::Db) -> Vec<IgnoredSender> {
    ignored_senders::list(&db.lock().unwrap(), "T1").unwrap()
}

#[test]
fn ignoring_a_direct_messages_tab_ignores_whom_slack_says_it_is_with() {
    let db = signed_in_db();
    let id = add_tab(&db, "D9", "Google Calendar", true, &[]);
    let mut asked = Vec::new();
    add_sender_of_tab(&db, id, &mut |channel| (asked.push(channel.to_string()), Ok("UCAL".to_string())).1).unwrap();
    assert_eq!(asked, ["D9"]);
    assert_eq!(ignored(&db), vec![sender("UCAL", "Google Calendar")]);
    let failing = add_sender_of_tab(&db, id, &mut |_| Err("Slack is down.".into()));
    assert_eq!(failing, Err("Slack is down.".into()));
}

#[test]
fn ignoring_a_channels_tab_ignores_who_called_on_the_user_or_says_no_one_did() {
    let db = signed_in_db();
    let id = add_tab(&db, "C1", "#billing", false, &[message("UBOB", "bob", true)]);
    add_sender_of_tab(&db, id, &mut |_| panic!("a channel has no one it is with")).unwrap();
    assert_eq!(ignored(&db), vec![sender("UBOB", "bob")]);
    let quiet = add_tab(&db, "C2", "#general", false, &[message("UANN", "ann", false)]);
    assert_eq!(add_sender_of_tab(&db, quiet, &mut |_| unreachable!()), Err("No message here calls on you, so there is no sender to ignore.".into()));
}

#[test]
fn signed_out_no_tab_sender_is_ignored() {
    let db = std::sync::Mutex::new(db::open(":memory:").unwrap());
    assert_eq!(add_sender_of_tab(&db, 1, &mut |_| unreachable!()), Err("Sign in to Slack first.".into()));
}

#[test]
fn whom_a_direct_message_is_with_comes_from_its_channel() {
    assert_eq!(other_user(&json!({ "channel": { "id": "D9", "user": "UCAL" } })), Ok("UCAL".into()));
    assert_eq!(other_user(&json!({ "channel": { "id": "D9" } })), Err("Slack did not say who this direct message is with.".into()));
}
