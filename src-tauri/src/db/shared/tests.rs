use super::*;

fn memory_db() -> Connection {
    crate::db::open(":memory:").unwrap()
}

fn phone() -> Device {
    Device { id: "nPHONE".into(), login: "will@example.com".into(), name: "wills-iphone".into(), os: "iOS".into() }
}

#[test]
fn invites_are_added_renamed_listed_and_removed() {
    let c = memory_db();
    assert!(!is_invited(&c, "daniel@example.com").unwrap());
    invite(&c, "daniel@example.com", "Daniel").unwrap();
    invite(&c, "priya@example.com", "Priya").unwrap();
    invite(&c, "daniel@example.com", "Daniel K").unwrap();
    assert!(is_invited(&c, "daniel@example.com").unwrap());
    let names: Vec<_> = invites(&c).unwrap().into_iter().map(|i| (i.login, i.name)).collect();
    assert_eq!(names.len(), 2);
    assert!(names.contains(&("daniel@example.com".into(), "Daniel K".into())));
    remove_invite(&c, "daniel@example.com").unwrap();
    assert!(!is_invited(&c, "daniel@example.com").unwrap());
    assert_eq!(invites(&c).unwrap().len(), 1);
}

#[test]
fn a_device_is_pinned_once_and_can_be_removed() {
    let c = memory_db();
    assert!(!is_pinned(&c, "nPHONE").unwrap());
    pin_device(&c, &phone()).unwrap();
    pin_device(&c, &Device { name: "renamed".into(), ..phone() }).unwrap();
    assert!(is_pinned(&c, "nPHONE").unwrap());
    let all = paired_devices(&c).unwrap();
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].device.name, "renamed");
    unpin_device(&c, "nPHONE").unwrap();
    assert!(paired_devices(&c).unwrap().is_empty());
}

#[test]
fn a_device_asks_once_and_keeps_its_answer() {
    let c = memory_db();
    assert_eq!(device_access(&c, "nPHONE").unwrap(), None);
    assert!(ask_access(&c, &phone(), "100.88.14.2").unwrap());
    assert!(!ask_access(&c, &phone(), "100.88.14.2").unwrap());
    assert_eq!(device_access(&c, "nPHONE").unwrap().as_deref(), Some("asking"));
    set_device_access(&c, "nPHONE", "read").unwrap();
    assert!(!ask_access(&c, &phone(), "100.88.14.2").unwrap());
    assert_eq!(device_access(&c, "nPHONE").unwrap().as_deref(), Some("read"));
    let requests = device_requests(&c).unwrap();
    assert_eq!((requests.len(), requests[0].ip.as_str(), requests[0].device.clone()), (1, "100.88.14.2", phone()));
    forget_device(&c, "nPHONE").unwrap();
    assert_eq!(device_access(&c, "nPHONE").unwrap(), None);
}

#[test]
fn only_read_or_refused_answers_a_device_that_asked() {
    let c = memory_db();
    assert!(set_device_access(&c, "nPHONE", "read").unwrap_err().contains("not asked"));
    ask_access(&c, &phone(), "ip").unwrap();
    assert!(set_device_access(&c, "nPHONE", "full").unwrap_err().contains("not an answer"));
    set_device_access(&c, "nPHONE", "refused").unwrap();
    assert_eq!(device_access(&c, "nPHONE").unwrap().as_deref(), Some("refused"));
}

#[test]
fn chat_keeps_the_newest_messages_oldest_first() {
    let c = memory_db();
    let first = post(&c, "will@example.com", "Will", "hello", "message", None).unwrap();
    assert_eq!((first.author.as_str(), first.text.as_str(), first.kind.as_str(), &first.delivery), ("will@example.com", "hello", "message", &None));
    for i in 0..CHAT_LIMIT {
        post(&c, CLAUDE, "Claude", &format!("answer {i}"), "claude", None).unwrap();
    }
    let all = chat(&c).unwrap();
    assert_eq!(all.len(), CHAT_LIMIT as usize);
    assert_eq!(all[0].text, "answer 0");
    assert_eq!(all.last().unwrap().text, format!("answer {}", CHAT_LIMIT - 1));
    assert_eq!(message(&c, first.id).unwrap(), first);
    assert!(message(&c, 99999).unwrap_err().contains("No chat message"));
}

fn deliver(c: &Connection, session: &str, conversation: &str, entries: i64, time: &str) -> i64 {
    add_delivery(c, &NewDelivery { kind: "log", key: session, name: conversation, link: None, by_name: "Will", entries, last_time: time, text: "log" }).unwrap()
}

#[test]
fn deliveries_continue_where_the_last_stopped_until_withdrawn() {
    let c = memory_db();
    assert_eq!(delivered_to(&c, "log", "s1").unwrap(), None);
    let id = deliver(&c, "s1", "Queue jump", 4, "10:48");
    deliver(&c, "s1", "Queue jump (renamed)", 5, "10:52");
    deliver(&c, "s2", "Other", 2, "11:00");
    assert_eq!(delivered_to(&c, "log", "s1").unwrap().as_deref(), Some("10:52"));
    assert_eq!(delivered_to(&c, "assistant", "s1").unwrap(), None);
    assert_eq!(deliveries(&c).unwrap()[0].id, id);
    assert_eq!(latest(&c, "log", "s1").unwrap().map(|d| d.name), Some("Queue jump (renamed)".into()));
    let held = holdings(&c).unwrap();
    assert_eq!(held.len(), 2);
    assert_eq!((held[0].name.as_str(), held[0].last_time.as_str()), ("Queue jump (renamed)", "10:52"));
    assert_eq!(revoke(&c, "log", "s1").unwrap(), 2);
    assert_eq!(revoke(&c, "log", "s1").unwrap(), 0);
    assert_eq!(delivered_to(&c, "log", "s1").unwrap(), None);
    assert_eq!(latest(&c, "log", "s1").unwrap(), None);
    assert_eq!(holdings(&c).unwrap().iter().map(|h| h.key.as_str()).collect::<Vec<_>>(), ["s2"]);
}

#[test]
fn a_snapshot_without_a_time_is_stamped_when_stored() {
    let c = memory_db();
    let d = NewDelivery { kind: "brief", key: "7", name: "Dark mode", link: Some("https://harness.invalid/queue/7"), by_name: "Will", entries: 0, last_time: "", text: "brief" };
    add_delivery(&c, &d).unwrap();
    let got = latest(&c, "brief", "7").unwrap().unwrap();
    assert_eq!(got.last_time, got.at);
    assert_eq!(got.link.as_deref(), Some("https://harness.invalid/queue/7"));
}

#[test]
fn a_delivery_line_carries_its_delivery() {
    let c = memory_db();
    let id = deliver(&c, "s1", "Queue jump", 4, "10:48");
    let line = post(&c, "daniel@example.com", "Daniel", "", "delivery", Some(id)).unwrap();
    let want = DeliveryLine { id, kind: "log".into(), key: "s1".into(), name: "Queue jump".into(), link: None, entries: 4, last_time: "10:48".into() };
    assert_eq!(line.delivery, Some(want.clone()));
    // Still there once withdrawn, for the line that tells of it.
    revoke(&c, "log", "s1").unwrap();
    assert_eq!(chat(&c).unwrap()[0].delivery, Some(want));
}

#[test]
fn ending_the_chat_deletes_messages_deliveries_and_invites_but_keeps_devices() {
    let c = memory_db();
    let id = deliver(&c, "s1", "Queue jump", 4, "10:48");
    post(&c, "daniel@example.com", "Daniel", "", "delivery", Some(id)).unwrap();
    post(&c, OWNER, "Will", "hello", "message", None).unwrap();
    invite(&c, "daniel@example.com", "Daniel").unwrap();
    pin_device(&c, &phone()).unwrap();
    ask_access(&c, &Device { id: "nPAD".into(), ..phone() }, "100.88.14.3").unwrap();
    set_device_access(&c, "nPAD", "read").unwrap();

    end_chat(&c).unwrap();

    assert!(chat(&c).unwrap().is_empty());
    assert!(deliveries(&c).unwrap().is_empty());
    assert!(holdings(&c).unwrap().is_empty());
    assert!(invites(&c).unwrap().is_empty());
    assert!(!is_invited(&c, "daniel@example.com").unwrap());
    assert!(is_pinned(&c, "nPHONE").unwrap());
    assert_eq!(device_access(&c, "nPAD").unwrap().as_deref(), Some("read"));
    // The chat starts again from nothing.
    assert_eq!(post(&c, OWNER, "Will", "again", "message", None).unwrap().text, "again");
}

#[test]
fn ending_an_empty_chat_does_nothing() {
    let c = memory_db();
    end_chat(&c).unwrap();
    assert!(chat(&c).unwrap().is_empty());
}
