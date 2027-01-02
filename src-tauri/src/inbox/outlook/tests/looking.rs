//! What changed in the mailbox, by Graph's delta query on the inbox and on sent items.

use std::collections::HashSet;

use serde_json::{json, Value};

use super::super::sync::ChangedThread;
use super::{looked, CallError};

fn changed(id: &str, thread: &str, minute: u32) -> Value {
    json!({ "id": id, "conversationId": thread, "isDraft": false, "receivedDateTime": format!("2027-05-03T10:{minute:02}:00Z") })
}

fn link(folder: &str, n: u32) -> String {
    format!("https://graph.microsoft.com/v1.0/me/mailFolders/{folder}/messages/delta?$deltatoken={n}")
}

fn thread(id: &str, new: super::New, read_anyway: bool) -> ChangedThread {
    ChangedThread { id: id.into(), new, read_anyway }
}

#[test]
fn the_first_look_reads_the_inbox_s_newest_threads_since_a_date_and_keeps_each_folder_s_link() {
    let answers = |url: &str| {
        Ok(match url {
            _ if url.contains("skiptoken") => json!({ "value": [changed("m3", "b", 3), { "id": "m9", "@removed": { "reason": "deleted" } }], "@odata.deltaLink": link("inbox", 1) }),
            _ if url.contains("/inbox/") => json!({ "value": [changed("m1", "a", 1), changed("m2", "a", 2)], "@odata.nextLink": "https://graph.microsoft.com/v1.0/me/mailFolders/inbox/messages/delta?skiptoken=p" }),
            _ => json!({ "value": [changed("m5", "c", 5)], "@odata.deltaLink": link("sentitems", 1) }),
        })
    };
    let (threads, links, asked) = looked(answers, &[], &[]);
    assert_eq!(threads, [thread("a", super::New::None, true), thread("b", super::New::None, true)]);
    assert_eq!((links["inbox"].as_str(), links["sentitems"].as_str()), (link("inbox", 1).as_str(), link("sentitems", 1).as_str()));
    assert!(asked[0].contains("/me/mailFolders/inbox/messages/delta?") && asked[0].contains("$filter=receivedDateTime%20ge%202027-04-03T10%3A00%3A00Z"), "{}", asked[0]);
}

#[test]
fn a_later_look_follows_the_links_and_only_emails_the_inbox_does_not_have_are_new() {
    let answers = |url: &str| {
        Ok(if url.contains("/inbox/") {
            json!({ "value": [changed("m1", "a", 1), changed("m2", "b", 2)], "@odata.deltaLink": link("inbox", 2) })
        } else {
            json!({ "value": [changed("m3", "a", 3)], "@odata.deltaLink": link("sentitems", 2) })
        })
    };
    let (threads, links, asked) = looked(answers, &[("inbox", &link("inbox", 1)), ("sentitems", &link("sentitems", 1))], &["m2"]);
    assert_eq!(asked, [link("inbox", 1), link("sentitems", 1)]);
    assert_eq!(threads, [thread("a", super::New::These(HashSet::from(["m1".into(), "m3".into()])), false), thread("b", super::New::None, false)]);
    assert_eq!(links["inbox"], link("inbox", 2));
}

#[test]
fn when_graph_no_longer_knows_a_link_the_folder_is_read_again_with_its_emails_new() {
    let answers = |url: &str| match url {
        _ if url.contains("deltatoken") => Err(CallError::NotFound("Microsoft refused this: syncStateNotFound".into())),
        _ if url.contains("/inbox/") => Ok(json!({ "value": [changed("m1", "a", 1)], "@odata.deltaLink": link("inbox", 5) })),
        _ => Ok(json!({ "value": [changed("m5", "c", 5)], "@odata.deltaLink": link("sentitems", 5) })),
    };
    let (threads, links, _) = looked(answers, &[("inbox", &link("inbox", 1)), ("sentitems", &link("sentitems", 1))], &[]);
    assert_eq!(threads, [thread("a", super::New::All, true)]);
    assert_eq!(links["sentitems"], link("sentitems", 5));
}

#[test]
fn a_list_of_changes_that_ends_without_a_link_is_an_error_and_so_is_a_sign_in_that_ended() {
    super::with_graph(|_| Ok(json!({ "value": [] })), |g| assert!(super::changes(g, &Default::default(), "x", &|_| Ok(false)).is_err()));
    let ended = |_: &str| Err(CallError::SignInEnded("x".into()));
    super::with_graph(ended, |g| assert!(matches!(super::changes(g, &Default::default(), "x", &|_| Ok(false)), Err(CallError::SignInEnded(_)))));
}
