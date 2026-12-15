use super::*;

fn memory_db() -> Connection {
    crate::db::open(":memory:").unwrap()
}

fn phone() -> Device {
    Device { id: "nPHONE".into(), login: "will@example.com".into(), name: "wills-iphone".into(), os: "iOS".into() }
}

fn projects(names: &[&str]) -> Vec<String> {
    names.iter().map(|n| n.to_string()).collect()
}

#[test]
fn invites_are_added_renamed_listed_and_removed_per_chat() {
    let c = memory_db();
    let one = new_chat(&c, "One", &[]).unwrap().id;
    let two = new_chat(&c, "Two", &[]).unwrap().id;
    assert!(!is_invited(&c, "daniel@example.com").unwrap());
    invite(&c, one, "daniel@example.com", "Daniel").unwrap();
    invite(&c, one, "priya@example.com", "Priya").unwrap();
    invite(&c, one, "daniel@example.com", "Daniel K").unwrap();
    invite(&c, two, "daniel@example.com", "Daniel").unwrap();
    assert!(is_invited(&c, "daniel@example.com").unwrap());
    let names: Vec<_> = invites(&c, one).unwrap().into_iter().map(|i| (i.login, i.name)).collect();
    assert_eq!(names.len(), 2);
    assert!(names.contains(&("daniel@example.com".into(), "Daniel K".into())));
    remove_invite(&c, one, "daniel@example.com").unwrap();
    assert_eq!(invites(&c, one).unwrap().len(), 1);
    // Still invited to the other chat.
    assert!(is_invited(&c, "daniel@example.com").unwrap());
    remove_invite(&c, two, "daniel@example.com").unwrap();
    assert!(!is_invited(&c, "daniel@example.com").unwrap());
}

#[test]
fn nobody_is_invited_to_a_chat_that_ended_or_never_started() {
    let c = memory_db();
    assert!(invite(&c, 7, "daniel@example.com", "Daniel").unwrap_err().contains("No chat 7"));
    let id = new_chat(&c, "One", &[]).unwrap().id;
    end_chat(&c, id).unwrap();
    assert!(invite(&c, id, "daniel@example.com", "Daniel").unwrap_err().contains("ended"));
}

#[test]
fn a_chat_is_started_with_its_context_and_listed_until_it_ends() {
    let c = memory_db();
    let one = new_chat(&c, "Dark mode", &projects(&["p1", "p2", "p1"])).unwrap();
    assert_eq!((one.title.as_str(), one.projects.clone()), ("Dark mode", projects(&["p1", "p2"])));
    let two = new_chat(&c, "Billing", &[]).unwrap();
    assert!(two.id > one.id);
    assert_eq!(chats(&c).unwrap(), [one.clone(), two.clone()]);
    set_chat_projects(&c, two.id, &projects(&["p3"])).unwrap();
    assert_eq!(chat_projects(&c, two.id).unwrap(), projects(&["p3"]));
    end_chat(&c, one.id).unwrap();
    assert_eq!(chats(&c).unwrap().iter().map(|ch| ch.id).collect::<Vec<_>>(), [two.id]);
    assert!(open_chat(&c, one.id).is_err());
    assert!(chat_projects(&c, one.id).unwrap().is_empty());
    // An ended chat's id is never given again.
    assert!(new_chat(&c, "Three", &[]).unwrap().id > two.id);
}

#[test]
fn a_guest_reaches_only_the_projects_of_their_open_chats() {
    let c = memory_db();
    let one = new_chat(&c, "One", &projects(&["p1", "p2"])).unwrap().id;
    let two = new_chat(&c, "Two", &projects(&["p2", "p3"])).unwrap().id;
    let other = new_chat(&c, "Other", &projects(&["p4"])).unwrap().id;
    invite(&c, one, "dan", "Dan").unwrap();
    invite(&c, two, "dan", "Dan").unwrap();
    invite(&c, other, "priya", "Priya").unwrap();
    assert_eq!(chats_for_login(&c, "dan").unwrap().iter().map(|ch| ch.id).collect::<Vec<_>>(), [one, two]);
    assert_eq!(guest_projects(&c, "dan").unwrap(), projects(&["p1", "p2", "p3"]));
    assert!(is_guest_of(&c, "dan", one).unwrap());
    assert!(!is_guest_of(&c, "dan", other).unwrap());
    assert!(guest_may_reach(&c, "dan", one, "p1").unwrap());
    assert!(!guest_may_reach(&c, "dan", one, "p3").unwrap());
    assert!(!guest_may_reach(&c, "dan", other, "p4").unwrap());
    // A project taken out of the context, and a chat that ended, are out of reach at once.
    set_chat_projects(&c, one, &projects(&["p2"])).unwrap();
    assert!(!guest_may_reach(&c, "dan", one, "p1").unwrap());
    end_chat(&c, two).unwrap();
    assert_eq!(guest_projects(&c, "dan").unwrap(), projects(&["p2"]));
    assert!(!is_guest_of(&c, "dan", two).unwrap());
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
fn a_chat_keeps_its_newest_messages_oldest_first() {
    let c = memory_db();
    let id = new_chat(&c, "One", &[]).unwrap().id;
    let other = new_chat(&c, "Two", &[]).unwrap().id;
    let first = post(&c, id, "will@example.com", "Will", "hello", "message").unwrap();
    assert_eq!((first.chat_id, first.author.as_str(), first.text.as_str(), first.kind.as_str()), (id, "will@example.com", "hello", "message"));
    post(&c, other, OWNER, "Will", "elsewhere", "message").unwrap();
    for i in 0..CHAT_LIMIT {
        post(&c, id, CLAUDE, "Claude", &format!("answer {i}"), "claude").unwrap();
    }
    let all = chat(&c, id).unwrap();
    assert_eq!(all.len(), CHAT_LIMIT as usize);
    assert_eq!(all[0].text, "answer 0");
    assert_eq!(all.last().unwrap().text, format!("answer {}", CHAT_LIMIT - 1));
    assert_eq!(chat(&c, other).unwrap().iter().map(|m| m.text.as_str()).collect::<Vec<_>>(), ["elsewhere"]);
    assert_eq!(message(&c, first.id).unwrap(), first);
    assert!(message(&c, 99999).unwrap_err().contains("No chat message"));
}

#[test]
fn nothing_is_posted_to_a_chat_that_ended() {
    let c = memory_db();
    let id = new_chat(&c, "One", &[]).unwrap().id;
    end_chat(&c, id).unwrap();
    assert!(post(&c, id, OWNER, "Will", "late", "message").unwrap_err().contains("No chat"));
}

#[test]
fn ending_a_chat_deletes_its_messages_invites_and_context_but_keeps_other_chats_and_devices() {
    let c = memory_db();
    let id = new_chat(&c, "One", &projects(&["p1"])).unwrap().id;
    let other = new_chat(&c, "Two", &projects(&["p2"])).unwrap().id;
    post(&c, id, OWNER, "Will", "hello", "message").unwrap();
    post(&c, other, OWNER, "Will", "stays", "message").unwrap();
    invite(&c, id, "daniel@example.com", "Daniel").unwrap();
    invite(&c, other, "priya@example.com", "Priya").unwrap();
    pin_device(&c, &phone()).unwrap();
    ask_access(&c, &Device { id: "nPAD".into(), ..phone() }, "100.88.14.3").unwrap();
    set_device_access(&c, "nPAD", "read").unwrap();

    end_chat(&c, id).unwrap();
    end_chat(&c, id).unwrap();

    assert!(chat(&c, id).unwrap().is_empty());
    assert!(invites(&c, id).unwrap().is_empty());
    assert!(!is_invited(&c, "daniel@example.com").unwrap());
    assert!(is_invited(&c, "priya@example.com").unwrap());
    assert_eq!(chat(&c, other).unwrap().len(), 1);
    assert_eq!(chat_projects(&c, other).unwrap(), projects(&["p2"]));
    assert!(is_pinned(&c, "nPHONE").unwrap());
    assert_eq!(device_access(&c, "nPAD").unwrap().as_deref(), Some("read"));
}

#[test]
fn a_view_is_set_on_an_open_chat_and_counted_and_cleared_when_it_ends() {
    let c = memory_db();
    let chat = new_chat(&c, "Chat", &[]).unwrap().id;
    assert_eq!((open_chat(&c, chat).unwrap().view, open_chat(&c, chat).unwrap().view_seq), (None, 0));
    let view = serde_json::json!({ "kind": "brief", "key": "7" });
    set_chat_view(&c, chat, &view).unwrap();
    set_chat_view(&c, chat, &view).unwrap();
    let opened = open_chat(&c, chat).unwrap();
    assert_eq!((opened.view, opened.view_seq), (Some(view.clone()), 2));
    end_chat(&c, chat).unwrap();
    assert!(set_chat_view(&c, chat, &view).unwrap_err().contains(&format!("No chat {chat}")));
    let ended: Option<String> = c.query_row("SELECT view FROM chats WHERE id = ?1", [chat], |r| r.get(0)).unwrap();
    assert_eq!(ended, None);
    assert!(set_chat_view(&c, 99, &view).is_err());
}
