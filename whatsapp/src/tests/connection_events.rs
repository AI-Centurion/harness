//! What Harness shows as the connection changes. Events that end the helper also end the process, so they have no test.

use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};
use whatsapp_rust::Jid;
use whatsapp_rust::types::events::{ClientOutdated, Connected, Disconnected, Event, PairSuccess, PairingQrCode, StreamReplaced, TempBanReason, TemporaryBan};
use whatsapp_rust::wacore::net::DisconnectReason;

use super::support::{helper, offline_client};
use crate::connection::on_connection_event;

/// What the helper writes when WhatsApp sends `event`.
async fn shown(test: &str, event: Event) -> Vec<Value> {
    let (helper, written) = helper(test);
    let client = offline_client(&helper.folder).await;
    on_connection_event(&Arc::new(helper), &client, &event).await;
    written.events()
}

fn ban(message: Option<&str>) -> Event {
    let ban = TemporaryBan::builder().code(TempBanReason::BroadcastList).expire(Duration::from_secs(600)).maybe_message(message.map(String::from)).build();
    Event::TemporaryBan(Box::new(ban))
}

#[tokio::test]
async fn linking_shows_the_code_then_connects() {
    let qr = PairingQrCode::builder().code("QR".into()).timeout(Duration::from_secs(20)).build();
    assert_eq!(shown("qr", Event::PairingQrCode(qr)).await, [json!({ "type": "state", "state": "linking", "code": "QR" })]);
    let paired = PairSuccess::builder().id(Jid::pn("111")).lid(Jid::pn("111")).business_name(String::new()).platform("iphone".into()).build();
    assert_eq!(shown("paired", Event::PairSuccess(paired)).await, [json!({ "type": "linked" }), json!({ "type": "state", "state": "connecting" })]);
    let connected = shown("connected", Event::Connected(Connected::builder().build())).await;
    assert_eq!(connected[0], json!({ "type": "state", "state": "connected" }));
}

#[tokio::test]
async fn a_lost_connection_says_why() {
    let why = async |test, event| {
        let shown = shown(test, event).await.remove(0);
        assert_eq!(shown["state"], "disconnected");
        shown["error"].as_str().unwrap_or_default().to_string()
    };
    assert_eq!(why("lost", Event::Disconnected(Disconnected::builder().reason(DisconnectReason::StreamEnded).build())).await, "");
    assert_eq!(why("ban", ban(None)).await, "WhatsApp has banned this account for 10 minutes.");
    assert_eq!(why("ban-message", ban(Some("Too many messages."))).await, "Too many messages.");
    assert!(why("outdated", Event::ClientOutdated(ClientOutdated::builder().build())).await.ends_with("Harness needs an update."));
    assert_eq!(why("replaced", Event::StreamReplaced(StreamReplaced::builder().build())).await, "Another copy of Harness is using this link.");
}
