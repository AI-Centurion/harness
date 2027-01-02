//! A conversation's messages, a page at a time, back to the last one Harness has or as far as the first sync goes.

use crate::account::Account;
use crate::api::Failure;
use crate::api::addresses::PAGE_SIZE;
use crate::parse::elements;
use crate::parse::messages::{ReceivedMessage, messages};

/// Pages read of each conversation at the first sync.
const HISTORY_PAGES: usize = 2;
/// Pages read at most to catch up on a conversation that had many messages while Harness was closed.
const CATCH_UP_PAGES: usize = 5;

/// What Harness should be given to go back to `since`, in milliseconds since 1970. With `history`, the newest pages
/// wherever they start; with neither, the newest page.
pub fn messages_back_to(
    account: &Account,
    conversation: &str,
    me: &str,
    since: Option<i64>,
    history: bool,
) -> Result<Vec<ReceivedMessage>, Failure> {
    let addresses = &account.linkedin.addresses;
    let most_pages = if history {
        HISTORY_PAGES
    } else {
        CATCH_UP_PAGES
    };
    let mut answer = account
        .linkedin
        .get_graphql(&addresses.messages(conversation))?;
    let mut all = Vec::new();
    for page in 1.. {
        let full = elements(&answer).len() >= PAGE_SIZE;
        let mut found = messages(&answer, conversation, me);
        let oldest = found.first().map(|m| m.sent_at_ms);
        found.append(&mut all);
        all = found;
        let older_wanted = history
            || since
                .zip(oldest)
                .is_some_and(|(since, oldest)| oldest > since);
        let Some(oldest) =
            oldest.filter(|_| full && older_wanted && page < most_pages && !account.is_ending())
        else {
            break;
        };
        answer = account
            .linkedin
            .get_graphql(&addresses.messages_before(conversation, oldest))?;
    }
    all.sort_by_key(|m| m.sent_at_ms);
    all.dedup_by(|a, b| a.message.id == b.message.id);
    Ok(all)
}
