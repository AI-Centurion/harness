//! One check of the inbox: the newest conversations, and the messages of those with new ones. At the first sync after
//! signing in, every conversation's newest pages are older messages, which open no tab.

use crate::account::Account;
use crate::api::Failure;
use crate::exchange::{Event, ReadUpTo};
use crate::parse::conversations::{InboxConversation, conversations};

use super::pages::messages_back_to;

pub fn check(account: &Account) -> Result<(), Failure> {
    let session = account.session().ok_or(Failure::SignedOut)?;
    let answer = account
        .linkedin
        .get_graphql(&account.linkedin.addresses.conversations(&session.profile))?;
    let history = !session.history_given;
    for inbox_conversation in conversations(&answer, &session.profile) {
        if account.is_ending() {
            return Ok(());
        }
        let given = session
            .newest_given
            .get(&inbox_conversation.conversation.address)
            .copied();
        if history || given.is_none_or(|given| inbox_conversation.last_activity > given) {
            catch_up(
                account,
                &session.profile,
                inbox_conversation,
                given,
                history,
            )?;
        }
    }
    if history {
        account.change_session(|s| s.history_given = true);
    }
    Ok(())
}

/// Gives Harness the conversation's messages since `given`, and remembers the newest.
fn catch_up(
    account: &Account,
    me: &str,
    inbox_conversation: InboxConversation,
    given: Option<i64>,
    history: bool,
) -> Result<(), Failure> {
    let InboxConversation {
        conversation,
        people,
        last_activity,
        read,
    } = inbox_conversation;
    let received = messages_back_to(account, &conversation.address, me, given, history)?;
    let mut update = Event {
        history,
        people,
        ..Event::update()
    };
    for message in received
        .into_iter()
        .filter(|m| history || given.is_none_or(|given| m.sent_at_ms > given))
    {
        if let Some(sender) = message.sender.filter(|s| !update.people.contains(s)) {
            update.people.push(sender);
        }
        update.messages.push(message.message);
    }
    if read {
        update.read_up_to.push(ReadUpTo {
            conversation: conversation.address.clone(),
            at: last_activity / 1000,
        });
    }
    let newest = update
        .messages
        .iter()
        .map(|m| m.sent_at * 1000)
        .chain(given)
        .chain([last_activity])
        .max()
        .unwrap_or(last_activity);
    let address = conversation.address.clone();
    update.conversations.push(conversation);
    account.output.update(update);
    account.change_session(|s| {
        s.newest_given.insert(address, newest);
    });
    Ok(())
}
