//! Sending texts, photos and files (PROTOCOL.md section 13; HARNESS-EXCHANGE.md `send` and `send_file`).

use std::sync::mpsc::channel;

use crate::account::addresses::{USER, conversation_address, conversation_id};
use crate::account::messages::is_failure;
use crate::account::state::{ConversationInfo, KeptMessage};
use crate::account::updates::fetch_conversation;
use crate::client::{Client, now_millis};
use crate::crypto::new_uuid;
use crate::exchange::{Event, Message as HarnessMessage};
use crate::wire::{FieldValue, Message};

const SEND: i64 = 3;
/// The phone accepted the message.
const ACCEPTED: i64 = 1;
/// Failed for a moment: send the same request again.
const TEMPORARY_FAILURES: [i64; 2] = [2, 3];
const REFUSED: i64 = 4;
/// The status of a message still on its way (PROTOCOL.md 11.2).
const SENDING: i64 = 5;

/// What to send: the parts of the message, and how Harness shows it until the phone confirms it.
pub struct Outgoing {
    pub conversation: String,
    pub parts: Vec<Message>,
    pub shown: HarnessMessage,
}

/// A text part {2 {1 text}}.
pub fn text_part(text: &str) -> Message {
    Message::new(5).message(2, Message::new(1).text(1, text))
}

/// Sends `outgoing` and waits up to 30 seconds for the phone to confirm or fail it. Harness gets the message as an
/// update before the answer; a failure after the wait arrives later as an edit.
pub fn send(client: &Client, outgoing: Outgoing) -> Result<(), String> {
    let conversation = conversation_id(&outgoing.conversation)?.to_string();
    let info = known_conversation(client, &conversation)?;
    let temporary_id = new_uuid();
    let (confirmed, confirmation) = channel();
    client
        .account()
        .awaiting_confirmation
        .insert(temporary_id.clone(), confirmed);
    let part_count = outgoing.parts.len();
    let body = send_request(client, &conversation, &info, &temporary_id, outgoing.parts);
    if let Err(e) = ask_until_accepted(client, body) {
        client.account().awaiting_confirmation.remove(&temporary_id);
        return Err(e);
    }
    match confirmation.recv_timeout(client.timing.send_confirmation) {
        Ok((_, status)) if is_failure(status) => {
            Err("The phone could not send the message.".into())
        }
        Ok((message, _)) => {
            client.output.emit(Event {
                messages: vec![message],
                ..Event::update()
            });
            Ok(())
        }
        Err(_) => {
            show_unconfirmed(
                client,
                &conversation,
                &temporary_id,
                part_count,
                outgoing.shown,
            );
            Ok(())
        }
    }
}

/// The conversation as the helper knows it, asking the phone for it first when it does not.
fn known_conversation(client: &Client, conversation: &str) -> Result<ConversationInfo, String> {
    if let Some(info) = client.account().conversations.get(conversation).cloned() {
        return Ok(info);
    }
    fetch_conversation(client, conversation);
    client
        .account()
        .conversations
        .get(conversation)
        .cloned()
        .ok_or_else(|| "The phone does not know this conversation.".to_string())
}

/// The send request's body, from the user's own participant and SIM in the conversation.
fn send_request(
    client: &Client,
    conversation: &str,
    info: &ConversationInfo,
    temporary_id: &str,
    parts: Vec<Message>,
) -> Message {
    let parts = parts.into_iter().map(FieldValue::Message).collect();
    let message = Message::new(12)
        .text(1, temporary_id)
        .text(7, conversation)
        .text(9, info.own_participant.clone())
        .with(10, FieldValue::List(parts))
        .text(12, temporary_id);
    let body = Message::new(8)
        .text(2, conversation)
        .message(3, message)
        .text(5, temporary_id);
    match client.account().sim_for(info) {
        Some((first, number)) => body.message(4, Message::new(2).int(1, first).int(2, number)),
        None => body,
    }
}

/// The phone accepted the message but sent no record of it in time: Harness gets it as sent under the temporary ID,
/// and the record, when it comes, is compared with what is kept here.
fn show_unconfirmed(
    client: &Client,
    conversation: &str,
    temporary_id: &str,
    part_count: usize,
    shown: HarnessMessage,
) {
    let waiting = KeptMessage {
        conversation: conversation.to_string(),
        harness_id: temporary_id.to_string(),
        sender: USER.into(),
        from_me: true,
        status: SENDING,
        text: shown.text.clone(),
        file_ready: true,
        parts: part_count,
        time: now_millis() * 1000,
        deleted: false,
    };
    {
        let mut account = client.account();
        account.awaiting_confirmation.remove(temporary_id);
        account
            .late_confirmations
            .insert(temporary_id.to_string(), waiting);
    }
    let shown = HarnessMessage {
        conversation: conversation_address(conversation),
        id: temporary_id.to_string(),
        sender: USER.into(),
        from_me: true,
        read: true,
        sent_at: now_millis() / 1000,
        ..shown
    };
    client.output.emit(Event {
        messages: vec![shown],
        ..Event::update()
    });
}

/// Sends the request, again after a wait when the phone fails it for a moment.
fn ask_until_accepted(client: &Client, body: Message) -> Result<(), String> {
    let mut waits = client.timing.send_retries.iter();
    loop {
        let outcome = client.ask_phone(SEND, Some(body.clone()), true)?.int(3);
        match outcome {
            ACCEPTED => return Ok(()),
            REFUSED => return Err("The phone refused to send it. Check that Google Messages is its default texting app.".into()),
            n if TEMPORARY_FAILURES.contains(&n) => match waits.next() {
                Some(wait) => std::thread::sleep(*wait),
                None => return Err("The phone could not send the message. Try again later.".into()),
            },
            other => return Err(format!("The phone could not send the message (outcome {other}).")),
        }
    }
}
