//! Linking with a QR code and the connection's state. The library reconnects on its own once started, also before the
//! first connection.

use std::sync::Arc;

use whatsapp_rust::bot::{Bot, BotHandle};
use whatsapp_rust::store::SqliteStore;
use whatsapp_rust::types::events::{ConnectFailureReason, Event as WhatsAppEvent, LoggedOut};
use whatsapp_rust::wacore::store::DevicePropsOverride;
use whatsapp_rust::Client;

use crate::events::{emit_names, on_message_event};
use crate::helper::Helper;
use crate::names::placeholder_name;
use crate::protocol::Event;

/// The name the phone shows under Linked devices.
const DEVICE_NAME: &str = "Harness";

/// Connects the account whose session is in `store`, or shows codes to link one, and handles what WhatsApp sends.
pub async fn start(helper: Arc<Helper>, store: SqliteStore) -> Result<BotHandle, String> {
    helper.output.state("connecting", "");
    let bot = Bot::builder()
        .with_backend(store)
        .with_device_props(DevicePropsOverride::new().with_os(DEVICE_NAME))
        .on_event(move |event, client| {
            let helper = helper.clone();
            async move {
                on_connection_event(&helper, &client, &event).await;
                on_message_event(&helper, &client, &event).await;
            }
        })
        .build()
        .await
        .map_err(|e| format!("Could not start WhatsApp: {e}"))?;
    Ok(bot.spawn())
}

pub async fn on_connection_event(helper: &Arc<Helper>, client: &Arc<Client>, event: &WhatsAppEvent) {
    match event {
        WhatsAppEvent::PairingQrCode(qr) => helper.output.emit(&Event { code: qr.code.clone(), ..Event::state("linking", "") }),
        WhatsAppEvent::PairSuccess(_) => {
            helper.output.emit(&Event { kind: "linked", ..Event::default() });
            helper.output.state("connecting", "");
        }
        WhatsAppEvent::PairingQrCodesExhausted(_) => helper.stop("The code ran out before it was scanned."),
        WhatsAppEvent::PairError(e) => helper.stop(&format!("WhatsApp refused the link: {}", e.error)),
        WhatsAppEvent::Connected(_) => {
            let account = client.pn().map(|own| placeholder_name(&own.to_non_ad())).unwrap_or_default();
            helper.output.emit(&Event { account, ..Event::state("connected", "") });
            let (helper, client) = (helper.clone(), client.clone());
            tokio::spawn(async move { emit_names(&helper, &client).await });
        }
        WhatsAppEvent::Disconnected(_) => helper.output.state("disconnected", ""),
        WhatsAppEvent::LoggedOut(out) => helper.stop(&logged_out_reason(out)),
        WhatsAppEvent::TemporaryBan(ban) => {
            let why = ban.message.clone().unwrap_or_else(|| format!("WhatsApp has banned this account for {} minutes.", ban.expire.as_secs() / 60));
            helper.output.state("disconnected", &why);
        }
        WhatsAppEvent::ClientOutdated(_) => {
            helper.output.state("disconnected", "WhatsApp no longer accepts this version of the WhatsApp library. Harness needs an update.")
        }
        WhatsAppEvent::StreamReplaced(_) => helper.output.state("disconnected", "Another copy of Harness is using this link."),
        _ => {}
    }
}

/// Why WhatsApp ended the link, in words for the user.
pub fn logged_out_reason(out: &LoggedOut) -> String {
    let said = out.logout_message.as_ref().and_then(|m| m.header.clone().or(m.subtext.clone()));
    let why = said.unwrap_or_else(|| match out.reason {
        ConnectFailureReason::AccountLocked => "the account is locked".into(),
        ConnectFailureReason::LoggedOut => "the device was removed".into(),
        ref other => format!("{other:?}"),
    });
    if out.on_connect { format!("WhatsApp refused this link: {why}") } else { format!("The phone removed this link: {why}") }
}
