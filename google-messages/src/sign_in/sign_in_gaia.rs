//! `SignInGaia`: an access token and the account's devices (PROTOCOL.md 3.3).

use serde_json::Value;

use crate::client::Client;
use crate::client::relay_calls::GoogleCall;
use crate::crypto::{RefreshKey, new_uuid};
use crate::session::DeviceAddress;
use crate::transport::addresses::SIGN_IN;
use crate::transport::{BrowserIdentity, RelayError};
use crate::wire::{FieldValue, JsonFields, Message};

/// What the bot check gave, for the one retry (PROTOCOL.md section 5).
#[derive(Clone, Debug, PartialEq)]
pub struct BotCheckAnswer {
    pub token: String,
    pub salt: String,
    pub identity: BrowserIdentity,
}

/// Signs in with the refresh key's public half, or only lists the devices when `refresh_key` is None (3.8).
pub fn sign_in_gaia(
    client: &Client,
    refresh_key: Option<&RefreshKey>,
    answer: Option<&BotCheckAnswer>,
) -> Result<Value, RelayError> {
    let session_id = client.session().session_id.clone();
    let mut details = Message::new(39).message(
        1,
        Message::new(2).int(1, 3).text(2, device_name(&session_id)),
    );
    if let Some(key) = refresh_key {
        details = details.with(
            36,
            FieldValue::BinaryInJson(Message::new(3).bytes(3, key.public_key_info())),
        );
    }
    if let Some(answer) = answer {
        details = details.message(
            39,
            Message::new(4)
                .text(1, answer.token.clone())
                .bytes(2, answer.salt.as_bytes().to_vec())
                .int(3, 1)
                .int(4, 1),
        );
    }
    let request = Message::new(4)
        .message(1, client.request_header(&new_uuid()))
        .message(2, details)
        .int(3, i64::from(refresh_key.is_none()))
        .text(4, "GDitto");
    let call = GoogleCall {
        identity: answer.map(|a| &a.identity),
        ..GoogleCall::post_json(SIGN_IN, &request)
    };
    let response = client.call_google(&call)?;
    serde_json::from_slice(&response.body).map_err(|e| {
        RelayError::unreachable(format!("Google's sign-in answer was unreadable: {e}"))
    })
}

/// `messages-web-` and the session ID's 16 bytes in hex.
pub fn device_name(session_id: &str) -> String {
    format!(
        "messages-web-{}",
        session_id.replace('-', "").to_ascii_lowercase()
    )
}

/// Keeps the addresses and access token of a sign-in reply.
pub fn keep_sign_in(client: &Client, reply: &Value) -> Result<(), String> {
    let reply = JsonFields::new(reply);
    let address = reply.message(3).message(1).message(1);
    let browser = DeviceAddress {
        user_number: address.int(1),
        source_id: address.text(2),
        network: address.text(3),
    };
    if browser.source_id.is_empty() {
        return Err("Google's sign-in answer had no address for this computer.".into());
    }
    client.keep_token(reply.message(4))?;
    let mut session = client.session();
    session.phone = DeviceAddress {
        source_id: browser.source_id.to_lowercase(),
        ..browser.clone()
    };
    session.browser = browser;
    Ok(())
}
