use super::*;
use crate::access::Peer;
use crate::db::shared::Device;

fn will() -> Peer {
    Peer { device: Device { id: "nMac".into(), login: "will@x.com".into(), name: "wills-mbp".into(), os: "macOS".into() }, name: "Will".into() }
}

#[test]
fn the_owner_has_full_access_under_their_own_name() {
    let w = whoami_for(None, Some(will()));
    assert_eq!(w, Whoami { access: Access::Full, login: "owner".into(), name: "Will".into(), owner: "Will".into(), mac: "wills-mbp".into() });
}

#[test]
fn a_caller_reads_the_owners_harness() {
    let daniel = Caller { login: "daniel@x.com".into(), name: "Daniel".into() };
    let w = whoami_for(Some(daniel), Some(will()));
    assert_eq!(w, Whoami { access: Access::Read, login: "daniel@x.com".into(), name: "Daniel".into(), owner: "Will".into(), mac: "wills-mbp".into() });
}

#[test]
fn without_tailscale_the_owner_is_unnamed() {
    assert_eq!(whoami_for(None, None), Whoami { access: Access::Full, login: "owner".into(), name: String::new(), owner: String::new(), mac: String::new() });
}

fn status() -> Value {
    serde_json::json!({
        "Self": { "UserID": 1 },
        "User": {
            "1": { "LoginName": "will@x.com", "DisplayName": "Will" },
            "25034679555830268": { "LoginName": "daniel@x.com", "DisplayName": "Daniel" },
            "3": { "LoginName": "priya@x.com", "DisplayName": "" },
            "4": { "LoginName": "tagged-devices", "DisplayName": "Tagged Devices" }
        },
        "Peer": {
            "a": { "UserID": 25034679555830268u64, "HostName": "daniels-old", "Online": false, "LastSeen": "2026-12-01T10:00:00Z" },
            "b": { "UserID": 25034679555830268u64, "HostName": "daniels-mbp", "Online": false, "LastSeen": "2026-12-03T10:00:00Z" },
            "c": { "UserID": 3, "HostName": "priyas-mbp", "Online": true, "LastSeen": "0001-01-01T00:00:00Z" },
            "d": { "UserID": 3, "HostName": "priyas-ipad", "Online": false, "LastSeen": "2026-12-03T10:00:00Z" },
            "e": { "UserID": 4, "Online": true, "Tags": ["tag:server"] },
            "f": { "UserID": 1, "Online": true },
            "g": { "UserID": 99, "Online": true },
            "h": { "UserID": 3, "Online": true, "Tags": ["tag:ci"] }
        }
    })
}

fn invite(login: &str, name: &str) -> shared::Invite {
    shared::Invite { login: login.into(), name: name.into(), added_at: "2026-12-14 10:00:00".into() }
}

#[test]
fn people_are_everyone_signed_in_but_the_owner() {
    let list = people(&status(), &[]);
    assert_eq!(
        list,
        [
            Person { login: "daniel@x.com".into(), name: "Daniel".into(), device: "daniels-mbp".into(), online: false, last_seen: Some("2026-12-03T10:00:00Z".into()), invited: false },
            Person { login: "priya@x.com".into(), name: "priya@x.com".into(), device: "priyas-mbp".into(), online: true, last_seen: None, invited: false },
        ]
    );
}

#[test]
fn invited_people_are_marked_and_kept_when_gone_from_the_tailnet() {
    let list = people(&status(), &[invite("daniel@x.com", "Dan"), invite("ann@x.com", "Ann")]);
    let names: Vec<_> = list.iter().map(|p| (p.name.as_str(), p.invited)).collect();
    assert_eq!(names, [("Ann", true), ("Daniel", true), ("priya@x.com", false)]);
}

#[test]
fn no_status_is_no_people() {
    assert_eq!(people(&Value::Null, &[]), []);
}

fn daniel() -> Caller {
    Caller { login: "daniel@x.com".into(), name: "Daniel".into() }
}

#[test]
fn a_chat_line_carries_the_callers_name_or_the_owners() {
    assert_eq!(author_for(Some(daniel()), Some(will())), daniel());
    assert_eq!(author_for(None, Some(will())), Caller { login: "owner".into(), name: "Will".into() });
    assert_eq!(author_for(None, None).name, "Owner");
    let unnamed = Peer { name: String::new(), ..will() };
    assert_eq!(owner_name(Some(unnamed)), "Owner");
}

#[test]
fn a_message_is_trimmed_and_neither_empty_nor_too_long() {
    assert_eq!(message_text("  hi \n").unwrap(), "hi");
    assert!(message_text(" \n ").unwrap_err().contains("Write a message"));
    assert!(message_text(&"x".repeat(crate::tools::MAX_TEXT + 1)).unwrap_err().contains("too long"));
}

#[test]
fn withdrawing_takes_back_every_delivery_of_a_conversation_and_says_so() {
    let c = crate::db::open(":memory:").unwrap();
    assert!(withdraw(&c, &daniel(), "s1", "s1").unwrap_err().contains("nothing of that conversation"));
    let add = |time: &str| {
        let d = shared::NewDelivery { session_id: "s1", transcript: "s1", conversation: "Queue jump", by_name: "Will", entries: 1, last_time: time, text: "t" };
        shared::add_delivery(&c, &d).unwrap()
    };
    add("10:00");
    let last = add("10:48");
    let line = withdraw(&c, &daniel(), "s1", "s1").unwrap();
    assert_eq!((line.kind.as_str(), line.name.as_str(), line.delivery.map(|d| d.id)), ("withdrawn", "Daniel", Some(last)));
    assert!(shared::holdings(&c).unwrap().is_empty());
}

#[test]
fn a_line_sent_to_claude_says_who_wrote_it_and_who_sent_it() {
    let c = crate::db::open(":memory:").unwrap();
    let m = shared::post(&c, shared::CLAUDE, "Claude", "It merged at 10:48.", "claude", None).unwrap();
    assert_eq!(forwarded(&m, "Will"), "It merged at 10:48.\n\n— Claude · sent by Will");
}

#[test]
fn the_chat_says_whether_sharing_is_on() {
    let c = crate::db::open(":memory:").unwrap();
    assert!(chat_in(&c).unwrap().sharing);
    crate::db::set_setting(&c, crate::remote::SHARING, "false").unwrap();
    assert!(!chat_in(&c).unwrap().sharing);
}
