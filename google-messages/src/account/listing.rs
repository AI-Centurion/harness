//! Listing the inbox's conversations (PROTOCOL.md 10.1).

use super::conversations::conversation_id;
use super::updates::conversations_changed;
use crate::client::Client;
use crate::client::requests::{FIRST_LISTING, PhoneRequest, RequestData};
use crate::live::pings::sleep_unless_stopping;
use crate::wire::{Fields, Message};

const LIST_CONVERSATIONS: i64 = 1;
const PAGE: i64 = 25;
const INBOX: i64 = 1;
/// Pages of older conversations listed after linking, beyond the first.
pub const OLDER_PAGES_AFTER_LINKING: usize = 9;

/// Lists the 25 most recent conversations. `first_after_connecting`: the first listing of a connection.
pub fn list_recent_conversations(client: &Client, first_after_connecting: bool) {
    list_conversations(client, first_after_connecting, 0);
}

/// Lists the recent conversations, then up to `older_pages` more pages, waiting between them.
pub fn list_conversations(client: &Client, first_after_connecting: bool, older_pages: usize) {
    client.account().listing = true;
    let mut continuation: Option<Fields> = None;
    for page in 0..=older_pages {
        if page > 0 && !sleep_unless_stopping(client, client.timing.conversation_pages) {
            break;
        }
        let Some(reply) = list_page(
            client,
            first_after_connecting && page == 0,
            continuation.as_ref(),
        ) else {
            break;
        };
        let records = reply.messages(2);
        catch_up_where_behind(client, &records);
        conversations_changed(client, &records);
        let next = reply.message(5);
        if records.is_empty() || !reply.has(5) || continuation.as_ref() == Some(&next) {
            break;
        }
        continuation = Some(next);
    }
    client.account().listing = false;
}

fn list_page(
    client: &Client,
    first_after_connecting: bool,
    continuation: Option<&Fields>,
) -> Option<Fields> {
    let mut body = Message::new(5).int(2, PAGE).int(4, INBOX);
    if let Some(from) = continuation {
        body = body.message(5, Message::new(2).text(1, from.text(1)).int(2, from.int(2)));
    }
    let mut request = PhoneRequest::new(LIST_CONVERSATIONS, None);
    request.data = RequestData::Encrypted(body);
    if first_after_connecting {
        request.message_kind = FIRST_LISTING;
    }
    match client
        .ask_phone_for(request, false)
        .and_then(|reply| Fields::parse(&reply.decrypted))
    {
        Ok(reply) => Some(reply),
        Err(e) => {
            log::warn!("could not list conversations: {e}");
            None
        }
    }
}

/// Conversations seen before whose latest message the helper does not know got messages while it was away.
fn catch_up_where_behind(client: &Client, records: &[Fields]) {
    let behind: Vec<String> = {
        let account = client.account();
        records
            .iter()
            .filter(|r| {
                let id = conversation_id(r);
                let latest = r.text(17);
                account.history_loaded.contains(&id)
                    && !latest.is_empty()
                    && !account.messages.contains_key(&latest)
            })
            .map(conversation_id)
            .collect()
    };
    if !behind.is_empty() {
        client.spawn(move |client| {
            behind
                .iter()
                .for_each(|id| super::history::catch_up(client, id))
        });
    }
}
