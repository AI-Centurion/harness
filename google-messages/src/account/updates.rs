//! The updates the phone sends to the active web client (PROTOCOL.md 9.5, 10.3 and 11.4).

use std::sync::atomic::Ordering;

use super::conversations::{add_conversation, conversation_id, sim_payload};
use super::records::translate;
use crate::client::Client;
use crate::client::requests::PhoneRequest;
use crate::exchange::Event;
use crate::wire::Fields;

const ANSWER_BROWSER_THERE: i64 = 17;
const GET_CONVERSATION: i64 = 43;
pub const TAKEN_OVER: &str =
    "Google Messages was opened in another browser, so no new messages come here.";

/// `old`: the relay sent it again at the start of the stream, so its messages do not open tabs.
pub fn handle_update(client: &Client, update: &Fields, old: bool) {
    if update.has(2) {
        conversations_changed(client, &update.message(2).messages(2));
    }
    if update.has(3) {
        messages_changed(client, update.message(3).messages(2), old);
    }
    if update.has(5) {
        keep_sims(client, &update.message(5).messages(2));
    }
    if update.has(6) {
        alert(client, update.message(6).int(2));
    }
    if update.has(7) {
        client.spawn(|client| {
            let _ = client.send_to_phone(&PhoneRequest::new(ANSWER_BROWSER_THERE, None));
        });
    }
}

/// Sends the conversations to Harness; those new to the helper get their older messages loaded.
pub fn conversations_changed(client: &Client, records: &[Fields]) {
    let mut update = Event::update();
    let mut new = Vec::new();
    {
        let mut account = client.account();
        for record in records {
            let info = add_conversation(record, &mut update);
            let id = conversation_id(record);
            if !account.history_loaded.contains(&id) {
                new.push(id.clone());
            }
            account.conversations.insert(id, info);
        }
    }
    client.output.update(update);
    if !new.is_empty() {
        client.spawn(move |client| {
            new.iter()
                .for_each(|id| super::history::load_newest(client, id))
        });
    }
}

fn messages_changed(client: &Client, records: Vec<Fields>, old: bool) {
    let translated = translate(
        &mut client.account(),
        &records,
        if old { i64::MAX } else { 0 },
    );
    let update = Event {
        messages: translated.messages,
        edits: translated.edits,
        history: old,
        ..Event::update()
    };
    if translated.unknown_conversations.is_empty() {
        client.output.update(update);
        return;
    }
    let unknown = translated.unknown_conversations;
    client.spawn(move |client| {
        for id in &unknown {
            fetch_conversation(client, id);
        }
        client.output.update(update);
    });
}

/// Asks the phone for one conversation, so that Harness knows it before its messages.
pub fn fetch_conversation(client: &Client, id: &str) {
    match client.ask_phone(
        GET_CONVERSATION,
        Some(crate::wire::Message::new(1).text(1, id)),
        false,
    ) {
        Ok(reply) => conversations_changed(client, &[reply.message(1)]),
        Err(e) => log::warn!("could not get a conversation: {e}"),
    }
}

/// SIM cards {7 {1 participant ID}, 5 {1 SIM payload}}.
fn keep_sims(client: &Client, cards: &[Fields]) {
    let mut account = client.account();
    for card in cards {
        if let Some(payload) = sim_payload(&card.message(5).message(1)) {
            account.sims.insert(card.message(7).text(1), payload);
        }
    }
}

fn alert(client: &Client, kind: i64) {
    match kind {
        1 | 7 | 8 => {
            client.live.taken_over.store(true, Ordering::SeqCst);
            client.output.state("disconnected", TAKEN_OVER);
        }
        2 => {
            client.live.taken_over.store(false, Ordering::SeqCst);
            crate::live::connected(client);
        }
        11 | 13 | 15 => client.account().syncing = true,
        12 | 14 => {
            client.account().syncing = false;
            if kind == 12 {
                client.spawn(|client| super::listing::list_recent_conversations(client, false));
            }
        }
        _ => {}
    }
}
