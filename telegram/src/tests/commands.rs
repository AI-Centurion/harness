//! Harness's commands: reply, read, download, unlink.

use std::sync::atomic::Ordering;

use serde_json::json;

use super::support::{helper, MadeUpAccount};
use crate::commands::answer;
use crate::protocol::Command;

fn command(request: i64, kind: &str, conversation: &str) -> Command {
    Command { request, kind: kind.into(), conversation: conversation.into(), ..Command::default() }
}

#[tokio::test]
async fn a_reply_is_sent_and_shown_as_mine() {
    let (helper, written, _) = helper("reply", MadeUpAccount::default());
    let _ = helper.own.set("999".into());
    answer(&helper, Command { text: "On my way".into(), ..command(1, "send", "111") }).await;
    assert_eq!(helper.account.asked(), ["send 111 On my way"]);
    let events = written.events();
    let sent = &events[0]["messages"][0];
    assert_eq!((sent["id"].as_str(), sent["sender"].as_str(), sent["from_me"].as_bool()), (Some("77"), Some("999"), Some(true)));
    assert_eq!((sent["text"].as_str(), sent["sent_at"].as_i64()), (Some("On my way"), Some(1_700_000_500)));
    assert_eq!(events[1], json!({ "type": "answer", "request": 1 }));
}

#[tokio::test]
async fn reading_marks_the_chat_read_and_a_bad_address_is_refused() {
    let (helper, written, _) = helper("read", MadeUpAccount::default());
    answer(&helper, command(1, "read", "-1000000000333")).await;
    answer(&helper, command(2, "read", "maria")).await;
    assert_eq!(helper.account.asked(), ["read -1000000000333"]);
    assert_eq!(written.events()[1]["error"], "not a Telegram chat: maria");
}

#[tokio::test]
async fn a_file_is_downloaded_once_and_then_found_on_disk() {
    let (helper, written, _) = helper("download", MadeUpAccount::default());
    let download = |request| Command { message_id: "8".into(), ..command(request, "download", "-222") };
    answer(&helper, download(1)).await;
    answer(&helper, download(2)).await;
    assert_eq!(helper.account.asked(), ["download -222 8"]);
    let file = helper.folder.join("media").join("-222_8");
    assert_eq!(std::fs::read(&file).unwrap(), b"file");
    assert_eq!(written.events()[1]["file"], file.display().to_string());
    answer(&helper, Command { message_id: "404".into(), ..command(3, "download", "-222") }).await;
    answer(&helper, Command { message_id: "../x".into(), ..command(4, "download", "-222") }).await;
    assert_eq!(written.events()[2]["error"], "This message has no file.");
    assert_eq!(written.events()[3]["error"], "not a Telegram message: ../x");
}

#[tokio::test]
async fn unlinking_signs_out_and_ends_the_helper() {
    let (helper, written, ended) = helper("unlink", MadeUpAccount::default());
    answer(&helper, command(1, "unlink", "")).await;
    assert_eq!(helper.account.asked(), ["sign out"]);
    assert_eq!(written.events(), [json!({ "type": "answer", "request": 1 }), json!({ "type": "state", "state": "unlinked" })]);
    assert!(ended.load(Ordering::SeqCst));
}

#[tokio::test]
async fn an_unknown_command_is_refused() {
    let (helper, written, ended) = helper("unknown", MadeUpAccount::default());
    answer(&helper, command(1, "typing", "111")).await;
    assert_eq!(written.events()[0]["error"], "unknown command \"typing\"");
    assert!(helper.account.asked().is_empty() && !ended.load(Ordering::SeqCst));
}
