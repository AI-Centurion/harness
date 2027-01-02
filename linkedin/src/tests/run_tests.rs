use serde_json::{Value, json};

use super::made_up::{FROM_ACME, LEASE, MARIA, OAK_STREET, PHOTO, WITH_MARIA, message};
use super::running::{Running, new_folder};
use super::stand_in::StandIn;

fn sign_in() -> Value {
    json!({ "type": "sign_in", "cookies": { "li_at": "good", "JSESSIONID": "\"ajax:7\"", "bcookie": "not wanted" } })
}

fn messages_of<'a>(update: &'a Value, conversation: &str) -> Vec<&'a Value> {
    update["messages"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|m| m["conversation"] == conversation)
        .collect()
}

fn is_history(event: &Value) -> bool {
    event["type"] == "update" && event["history"] == true
}

#[test]
fn signing_in_gives_the_older_messages_then_new_ones_and_a_reply_but_nothing_sponsored() {
    let mut running = Running::start(StandIn::start(), new_folder(), true);
    running.wait_for("linking", |e| e["state"] == "linking");
    assert_eq!(running.ask(1, sign_in())["error"], Value::Null);
    running.wait_for("connected", |e| {
        e["state"] == "connected" && e["account"] == "Will Hart"
    });
    let events = running.events();
    let linked = events.iter().position(|e| e["type"] == "linked").unwrap();
    assert!(
        events.iter().position(is_history).unwrap() > linked,
        "nothing of the account comes before linked"
    );

    let history: Vec<Value> = events.into_iter().filter(is_history).collect();
    let with_maria = history
        .iter()
        .find(|u| !messages_of(u, WITH_MARIA).is_empty())
        .unwrap();
    let ids: Vec<&str> = messages_of(with_maria, WITH_MARIA)
        .iter()
        .map(|m| m["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids.len(), 25, "both pages: {ids:?}");
    assert_eq!((ids[0], ids[24]), ("maria-1", "maria-25"));
    assert_eq!(
        with_maria["conversations"],
        json!([{ "address": WITH_MARIA, "name": "Maria Smith", "group": false }])
    );
    let fifth = messages_of(with_maria, WITH_MARIA)[4];
    assert_eq!(
        (fifth["sender"].as_str(), fifth["from_me"].as_bool()),
        (Some("user"), Some(true))
    );
    let oak = history
        .iter()
        .find(|u| !messages_of(u, OAK_STREET).is_empty())
        .unwrap();
    assert_eq!(
        messages_of(oak, OAK_STREET).len(),
        2,
        "the sponsored message is left out"
    );
    assert_eq!(oak["read_up_to"][0]["conversation"], OAK_STREET);
    assert!(
        running
            .events()
            .iter()
            .all(|e| !e.to_string().contains(FROM_ACME) && !e.to_string().contains("Acme")),
        "the sponsored conversation is left out"
    );

    let asked = running.stand_in.requests_to("/voyager/");
    assert!(
        asked
            .iter()
            .all(|r| r.header("csrf-token") == Some("ajax:7")
                && r.header("cookie") == Some("JSESSIONID=\"ajax:7\"; li_at=good"))
    );

    let new = message(
        "maria-26",
        1_700_000_000_000 + 26 * 60_000,
        MARIA,
        "Are you free on Friday?",
    );
    running
        .stand_in
        .inbox
        .lock()
        .unwrap()
        .conversation(WITH_MARIA)
        .messages
        .push(new);
    let update = running.wait_for("the new message", |e| {
        e["type"] == "update" && e.to_string().contains("maria-26")
    });
    assert_eq!(
        (
            update["history"].as_bool(),
            messages_of(&update, WITH_MARIA).len()
        ),
        (None, 1),
        "only the new message, opening a tab"
    );

    let answer = running.ask(
        2,
        json!({ "type": "send", "conversation": WITH_MARIA, "text": "Yes, after 2" }),
    );
    assert_eq!(answer["error"], Value::Null);
    let sent = running.stand_in.requests_to("createMessage");
    let body: Value = serde_json::from_str(&sent[0].body).unwrap();
    assert_eq!(
        (
            body["message"]["body"]["text"].as_str(),
            body["mailboxUrn"].as_str()
        ),
        (Some("Yes, after 2"), Some(super::made_up::ME))
    );
    let reply = running.wait_for("the reply", |e| {
        e["type"] == "update" && e.to_string().contains("Yes, after 2")
    });
    assert_eq!(messages_of(&reply, WITH_MARIA)[0]["from_me"], true);
    running.close();
}

#[test]
fn photos_and_files_are_fetched_when_opened_and_reading_tells_linkedin_nothing() {
    let mut running = Running::start(StandIn::start(), new_folder(), true);
    running.ask(1, sign_in());
    let history = running.wait_for("the older messages", |e| {
        is_history(e) && e.to_string().contains("maria-24")
    });
    let maria = messages_of(&history, WITH_MARIA);
    let (lease, photo) = (maria[22], maria[23]);
    assert_eq!(
        (
            photo["kind"].as_str(),
            lease["kind"].as_str(),
            lease["file_name"].as_str()
        ),
        (Some("image"), Some("document"), Some("Lease.pdf"))
    );
    assert!(
        running.stand_in.requests_to("/files/").is_empty(),
        "nothing is downloaded before it is opened"
    );

    for (n, (message, bytes)) in [(photo, PHOTO), (lease, LEASE), (photo, PHOTO)]
        .into_iter()
        .enumerate()
    {
        let command = json!({ "type": "download", "conversation": WITH_MARIA, "message_id": message["id"], "service_data": message["service_data"] });
        let answer = running.ask(n as i64 + 2, command);
        assert_eq!(
            std::fs::read(answer["file"].as_str().unwrap()).unwrap(),
            bytes
        );
    }
    assert_eq!(
        running.stand_in.requests_to("/files/").len(),
        2,
        "a file opened again is kept"
    );

    let before = running.stand_in.requests.lock().unwrap().len();
    let read = running.ask(9, json!({ "type": "read", "conversation": WITH_MARIA, "messages": [{ "id": "maria-24", "service_data": "" }] }));
    assert_eq!(read["error"], Value::Null);
    let after: Vec<String> = running.stand_in.requests.lock().unwrap()[before..]
        .iter()
        .map(|r| r.target.clone())
        .collect();
    assert!(
        after
            .iter()
            .all(|t| t.contains("queryId=messengerConversations.")),
        "only the regular check: {after:?}"
    );
    running.close();
}
