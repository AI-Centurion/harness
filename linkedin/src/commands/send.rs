//! Sending the user's text, only on Harness's send command. The sent message reaches Harness at once, as LinkedIn
//! gives it back.

use serde_json::{Value, json};

use crate::account::Account;
use crate::exchange::{Event, Message};
use crate::parse::messages::{USER, message};

pub fn send(account: &Account, conversation: &str, text: &str) -> Result<(), String> {
    let session = account.session().ok_or("LinkedIn is not linked.")?;
    if text.trim().is_empty() {
        return Err("There is no text to send.".into());
    }
    let origin_token = uuid::Uuid::new_v4().to_string();
    let answer = account
        .linkedin
        .post_json(
            &account.linkedin.addresses.send_message(),
            &create_message(conversation, &session.profile, text, &origin_token),
        )
        .map_err(|f| f.reason())?;
    let sent = message(&answer["value"], conversation, &session.profile)
        .map(|m| m.message)
        .filter(|m| m.from_me)
        .unwrap_or_else(|| Message {
            conversation: conversation.into(),
            id: origin_token,
            sender: USER.into(),
            from_me: true,
            read: true,
            kind: "text".into(),
            text: text.into(),
            sent_at: seconds_now(),
            ..Message::default()
        });
    account.output.update(Event {
        messages: vec![sent],
        ..Event::update()
    });
    account.keep_replaced_cookies();
    Ok(())
}

/// The body LinkedIn's page sends for a text message. `origin_token` lets LinkedIn drop a second copy.
pub fn create_message(conversation: &str, me: &str, text: &str, origin_token: &str) -> Value {
    json!({
        "message": {
            "body": { "attributes": [], "text": text },
            "renderContentUnions": [],
            "conversationUrn": conversation,
            "originToken": origin_token,
        },
        "mailboxUrn": me,
        "dedupeByClientGeneratedToken": false,
    })
}

fn seconds_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}
