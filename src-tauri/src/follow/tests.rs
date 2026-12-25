use std::sync::mpsc::{channel, Receiver};

use serde_json::json;

use super::*;
use crate::db;

const DANIEL: &str = "daniel";

/// Projects A (folder /code/a) and B (folder /code/b), and a chat about A that Daniel is invited to.
struct World {
    c: Connection,
    a: String,
    b: String,
    chat: i64,
    rooms: Rooms,
}

struct Someone {
    id: u64,
    inbox: Receiver<Value>,
}

impl Someone {
    fn received(&self) -> Vec<Value> {
        self.inbox.try_iter().collect()
    }

    /// What they got besides the list of people.
    fn shown(&self) -> Vec<Value> {
        self.received().into_iter().filter(|m| m["people"].is_null()).collect()
    }

    fn last_people(&self) -> Value {
        self.received().into_iter().rfind(|m| !m["people"].is_null()).unwrap()
    }
}

fn world() -> World {
    let c = db::open(":memory:").unwrap();
    let a = db::create_project(&c, "A").unwrap().id;
    let b = db::create_project(&c, "B").unwrap().id;
    db::add_project_context(&c, &a, "/code/a").unwrap();
    db::add_project_context(&c, &b, "/code/b").unwrap();
    let chat = shared::new_chat(&c, "About A", false, std::slice::from_ref(&a)).unwrap().id;
    shared::invite(&c, chat, DANIEL, "Daniel").unwrap();
    World { c, a, b, chat, rooms: Rooms::default() }
}

impl World {
    fn join_as(&mut self, name: &str, guest_login: Option<&str>, mac_window: bool) -> Result<Someone, String> {
        let (outbox, inbox) = channel();
        let send = Box::new(move |m| drop(outbox.send(m)));
        let joining = Joining { name: name.into(), guest_login: guest_login.map(String::from), mac_window, send };
        self.rooms.join(&self.c, self.chat, joining).map(|id| Someone { id, inbox })
    }

    fn owner(&mut self) -> Someone {
        self.join_as("Will", None, false).unwrap()
    }

    fn guest(&mut self) -> Someone {
        self.join_as("Daniel", Some(DANIEL), false).unwrap()
    }

    fn room(&mut self) -> &mut Room {
        self.rooms.by_chat.get_mut(&self.chat).unwrap()
    }

    fn send(&mut self, from: &Someone, message: Value) {
        let room = self.rooms.by_chat.get_mut(&self.chat).unwrap();
        match messages::read(message).unwrap() {
            FromPerson::Pointer(p) => drop(room.point(from.id, p)),
            m => room.receive(&self.c, from.id, m, |folders| folders),
        }
    }

    fn present(&mut self, from: &Someone, number: u64, page: Value) {
        self.send(from, json!({ "op": "present", "view": { "page_number": number, "page": page } }));
    }

    fn move_to(&mut self, from: &Someone, number: u64, page: Value) {
        self.send(from, json!({ "op": "view", "view": { "page_number": number, "page": page } }));
    }

    fn point(&mut self, from: &Someone, number: u64, project: Option<&str>) {
        let at = json!({ "anchor": "row", "x": 0.5, "y": 0.5, "project": project });
        self.send(from, json!({ "op": "pointer", "page_number": number, "cursor": at, "lines": [{ "id": 1, "points": [at] }] }));
        self.rooms.by_chat.get_mut(&self.chat).unwrap().send_pointers(&self.c);
    }
}

fn following(people: &Value) -> Vec<bool> {
    people["people"].as_array().unwrap().iter().map(|p| p["following"] == true).collect()
}

#[test]
fn follow_me_makes_everyone_else_follow_and_a_second_one_takes_over() {
    let mut w = world();
    let (will, daniel) = (w.owner(), w.guest());
    let page = json!({ "project": w.a });
    w.present(&will, 1, page.clone());
    let people = daniel.last_people();
    assert_eq!(people["presenter"], will.id);
    assert_eq!(people["you"], daniel.id);
    assert_eq!(people["people"][1], json!({ "id": daniel.id, "name": "Daniel", "color": 1, "following": true }));
    assert_eq!(following(&people), [false, true]);

    w.present(&daniel, 1, page.clone());
    let got = will.received();
    let people = got.iter().rfind(|m| !m["people"].is_null()).unwrap();
    assert_eq!(people["presenter"], daniel.id);
    assert_eq!(following(people), [true, false]);
    assert_eq!(got.last().unwrap()["view"]["page"], page);
}

#[test]
fn only_the_presenter_changes_the_view_and_only_what_changed_is_sent() {
    let mut w = world();
    let (will, phone) = (w.owner(), w.owner());
    let page = json!({ "project": w.b, "terminal": true });
    w.present(&will, 1, page.clone());
    assert_eq!(phone.shown(), [json!({ "view": { "page_number": 1, "page": page, "states": {} } })]);
    w.send(&will, json!({ "op": "view", "view": { "page_number": 1, "states": { "scroll": { "value": 4 } } } }));
    assert_eq!(phone.shown(), [json!({ "view": { "page_number": 1, "page": null, "states": { "scroll": 4 } } })]);
    let to_a = json!({ "project": w.a });
    w.move_to(&phone, 2, to_a);
    assert!(will.shown().is_empty());
}

#[test]
fn a_new_page_drops_the_states_of_the_last_one_and_keeps_those_beside_it() {
    let mut w = world();
    let (will, phone) = (w.owner(), w.owner());
    let states = json!({ "tab": { "value": "raw" }, "sidebar": { "project": "", "value": 1 } });
    let page = json!({ "project": w.a });
    w.send(&will, json!({ "op": "present", "view": { "page_number": 1, "page": page, "states": states } }));
    w.send(&phone, json!({ "op": "stop_following" }));
    phone.received();
    w.move_to(&will, 2, page);
    w.send(&phone, json!({ "op": "follow" }));
    assert_eq!(phone.shown().last().unwrap()["view"]["states"], json!({ "sidebar": 1 }));
}

#[test]
fn a_follower_leaves_and_rejoins_on_the_page_shown_now() {
    let mut w = world();
    let (will, daniel) = (w.owner(), w.guest());
    let page = json!({ "project": w.a });
    w.present(&will, 1, page.clone());
    w.send(&daniel, json!({ "op": "stop_following" }));
    daniel.received();
    w.move_to(&will, 2, page.clone());
    assert!(daniel.shown().is_empty());
    w.send(&daniel, json!({ "op": "follow" }));
    assert_eq!(daniel.shown()[0]["view"]["page_number"], 2);
}

#[test]
fn the_session_ends_when_the_presenter_stops_or_goes() {
    let mut w = world();
    let (will, daniel) = (w.owner(), w.guest());
    let page = json!({ "project": w.a });
    for how in 0..3 {
        w.present(&will, 1, page.clone());
        assert_eq!(following(&daniel.last_people()), [false, true]);
        match how {
            0 => w.send(&will, json!({ "op": "stop_presenting" })),
            1 => w.room().stop(will.id),
            _ => w.room().leave(will.id),
        }
        let people = daniel.last_people();
        assert!(people["presenter"].is_null());
        assert!(following(&people).iter().all(|f| !f));
    }
}

#[test]
fn a_follower_who_disconnects_or_is_no_longer_invited_is_dropped() {
    let mut w = world();
    let (will, phone, daniel) = (w.owner(), w.owner(), w.guest());
    let page = json!({ "project": w.a });
    w.present(&will, 1, page);
    w.room().leave(phone.id);
    assert_eq!(will.last_people()["people"].as_array().unwrap().len(), 2);
    w.room().remove_guest(DANIEL);
    let people = will.last_people();
    assert_eq!((people["people"].as_array().unwrap().len(), &people["presenter"]), (1, &json!(will.id)));
    daniel.received();
    assert!(daniel.inbox.recv().is_err(), "the sender is dropped, which ends the stream");
}

#[test]
fn a_reloaded_mac_window_replaces_itself() {
    let mut w = world();
    let (before, phone) = (w.join_as("Will", None, true).unwrap(), w.owner());
    let page = json!({ "project": w.a });
    w.present(&before, 1, page);
    let after = w.join_as("Will", None, true).unwrap();
    let people = phone.last_people();
    assert!(people["presenter"].is_null());
    let ids: Vec<_> = people["people"].as_array().unwrap().iter().map(|p| p["id"].clone()).collect();
    assert_eq!(ids, [json!(phone.id), json!(after.id)]);
}

#[test]
fn an_uninvited_guest_or_an_ended_chat_cannot_be_joined() {
    let mut w = world();
    assert!(w.join_as("Mallory", Some("mallory"), false).is_err());
    shared::end_chat(&w.c, w.chat).unwrap();
    assert!(w.join_as("Will", None, false).is_err());
}

#[test]
fn a_guest_gets_nothing_of_a_project_they_were_not_invited_to() {
    let mut w = world();
    let (will, daniel) = (w.owner(), w.guest());
    let (secret, open) = (json!({ "project": w.b, "brief": 7 }), json!({ "project": w.a }));
    w.send(&will, json!({ "op": "present", "view": { "page_number": 1, "page": secret, "states": { "tab": { "value": "x" } } } }));
    w.point(&will, 1, None);
    w.send(&will, json!({ "op": "view", "view": { "page_number": 1, "states": { "tab": { "value": "y" } } } }));
    assert_eq!(daniel.shown(), [json!({ "hidden": true })]);
    w.move_to(&will, 2, open);
    assert_eq!(daniel.shown()[0]["view"]["page"]["project"], w.a);
}

#[test]
fn a_guest_gets_no_state_or_pointer_beside_the_page_about_a_project_closed_to_them() {
    let mut w = world();
    let (will, daniel) = (w.owner(), w.guest());
    let (page, a, b) = (json!({ "project": w.a }), w.a.clone(), w.b.clone());
    let states = json!({ "a": { "project": a, "value": 1 }, "b": { "project": b, "value": 2 }, "owner": { "project": "", "value": 3 } });
    w.send(&will, json!({ "op": "present", "view": { "page_number": 1, "page": page, "states": states } }));
    assert_eq!(daniel.shown()[0]["view"]["states"], json!({ "a": 1 }));
    for hidden in ["", b.as_str()] {
        w.point(&will, 1, Some(hidden));
        assert_eq!(daniel.shown(), [json!({ "page_number": 1, "pointers": [{ "from": will.id, "cursor": null }] })]);
    }
    w.point(&will, 1, Some(&a));
    let at = json!({ "anchor": "row", "x": 0.5, "y": 0.5 });
    let pointer = json!({ "from": will.id, "cursor": at, "lines": [{ "id": 1, "points": [at] }] });
    assert_eq!(daniel.shown(), [json!({ "page_number": 1, "pointers": [pointer] })]);
}

#[test]
fn a_guest_stops_getting_a_project_taken_out_of_the_chat() {
    let mut w = world();
    let (will, daniel) = (w.owner(), w.guest());
    let page = json!({ "project": w.a });
    w.present(&will, 1, page);
    daniel.received();
    shared::remove_invite(&w.c, w.chat, DANIEL).unwrap();
    w.point(&will, 1, None);
    assert!(daniel.shown().is_empty());
    w.send(&will, json!({ "op": "view", "view": { "page_number": 1, "states": { "tab": { "value": "y" } } } }));
    assert_eq!(daniel.shown(), [json!({ "hidden": true })]);
}

#[test]
fn a_guest_sees_only_pages_they_could_open_themselves() {
    let w = world();
    let item = |project: &str| db::add_queue_item(&w.c, project, "work", &[], "t", false).unwrap().id;
    let (in_a, in_b) = (item(&w.a), item(&w.b));
    let sees = |page: Value| guest_page::may_see(&w.c, DANIEL, w.chat, &page, |folders| folders).unwrap();
    let view = |view: Value| sees(json!({ "project": w.a, "view": view }));
    assert!(sees(json!({ "project": null, "view": null })));
    assert!(sees(json!({ "project": w.a, "brief": in_a, "showBrief": true, "dialog": null })));
    assert!(sees(json!({ "project": w.a, "archived": in_a, "archivedDeleted": true })));
    assert!(!sees(json!({ "project": w.a, "brief": in_b })));
    assert!(!sees(json!({ "project": w.a, "archived": in_b })));
    assert!(!sees(json!({ "project": null, "brief": in_a })));
    for part in ["dialog", "terminal", "something new"] {
        assert!(!sees(json!({ "project": w.a, part: true })), "{part}");
    }
    assert!(view(json!({ "session": "project" })));
    assert!(view(json!({ "session": "project", "metrics": true })));
    assert!(view(json!({ "session": "s", "pr": 4, "cwd": "/code/a" })));
    assert!(view(json!({ "session": "s", "branch": "b", "file": "x.rs", "cwd": "/code/a/tree" })));
    assert!(view(json!({ "session": "project", "ticketIssue": in_a })));
    assert!(!view(json!({ "session": "s", "pr": 4, "cwd": "/code/b" })));
    assert!(!view(json!({ "session": "s", "pr": 4 })));
    assert!(!view(json!({ "session": "s" })));
    assert!(!view(json!({ "session": "project", "file": "/code/a/x.rs", "cwd": "/code/a" })));
    assert!(!view(json!({ "session": "project", "ticketIssue": in_b })));
    for part in ["global", "run", "artifact", "timer", "jiraIssue", "tree"] {
        assert!(!view(json!({ "session": "project", "metrics": true, part: true })), "{part}");
    }
}

#[test]
fn a_guest_cannot_present_a_page_that_is_closed_to_them() {
    let mut w = world();
    let (will, daniel) = (w.owner(), w.guest());
    let (closed, open) = (json!({ "project": w.b }), json!({ "project": w.a }));
    w.present(&daniel, 1, closed.clone());
    assert!(will.last_people()["presenter"].is_null());
    w.present(&daniel, 1, open);
    will.received();
    w.move_to(&daniel, 2, closed);
    assert!(will.shown().is_empty());
}

#[test]
fn a_pointer_counts_only_on_the_page_shown_and_from_someone_who_sees_it() {
    let mut w = world();
    let (will, phone, daniel) = (w.owner(), w.owner(), w.guest());
    let page = json!({ "project": w.a });
    w.present(&will, 1, page.clone());
    w.point(&phone, 1, None);
    assert_eq!(will.shown()[0]["pointers"][0]["from"], phone.id);
    assert_eq!(daniel.shown().len(), 2);
    assert_eq!(phone.shown().len(), 1, "nobody gets their own pointer back");
    w.move_to(&will, 2, page);
    w.point(&phone, 1, None);
    w.send(&phone, json!({ "op": "stop_following" }));
    w.point(&phone, 2, None);
    assert!(will.shown().is_empty());
}

#[test]
fn pointers_between_two_sends_go_out_together_with_the_last_cursor() {
    let mut w = world();
    let (will, phone) = (w.owner(), w.owner());
    let page = json!({ "project": w.a });
    w.present(&will, 1, page);
    phone.received();
    let pointer = |x: f64| {
        let at = json!({ "anchor": "row", "x": x, "y": 0.0 });
        serde_json::from_value(json!({ "page_number": 1, "cursor": at, "lines": [{ "id": 3, "points": [at] }] })).unwrap()
    };
    assert!(w.room().point(will.id, pointer(0.1)));
    assert!(!w.room().point(will.id, pointer(0.2)));
    w.rooms.by_chat.get_mut(&w.chat).unwrap().send_pointers(&w.c);
    let got = phone.shown();
    assert_eq!(got.len(), 1);
    assert_eq!(got[0]["pointers"][0]["cursor"]["x"], 0.2);
    assert_eq!(got[0]["pointers"][0]["lines"].as_array().unwrap().len(), 2);
}

#[test]
fn a_message_that_is_too_large_or_unknown_is_dropped() {
    assert!(messages::read(json!({ "op": "alive" })).is_some());
    assert!(messages::read(json!({ "op": "fly" })).is_none());
    assert!(messages::read(json!({ "op": "view", "view": { "page_number": 1, "page": "x".repeat(300_000) } })).is_none());
}
