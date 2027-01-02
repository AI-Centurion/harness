//! From start to end: signs in when needed, passes on the newest chats, then each update Telegram sends.

use std::sync::Arc;

use grammers_client::sender::{SenderPoolHandle, UpdatesConfiguration, UpdatesReceiver};
use grammers_client::InvocationError;
use grammers_session::storages::erase;
use grammers_session::updates::UpdatesLike;
use tokio::sync::mpsc::Receiver;

use crate::account::Account;
use crate::connection::{link, now};
use crate::events::update_of;
use crate::helper::{Helper, LinkStep};
use crate::history;
use crate::names::{person, Directory};
use crate::protocol::Event;
use crate::session_file::SessionFile;

pub const SIGNED_OUT: &str = "Telegram ended this sign-in. Link it again by scanning the code.";

/// Signs in, or finds the session signed in, and says who to. Gives this account's address.
pub async fn sign_in<A: Account>(helper: &Helper<A>, updates: &mut Receiver<UpdatesLike>) -> Result<String, String> {
    helper.output.state("connecting", "");
    let newly_linked = !helper.account.is_signed_in().await?;
    if newly_linked {
        link(helper, updates).await?;
    }
    helper.set_link_step(LinkStep::SignedIn);
    let me = person(&helper.account.me().await?);
    let _ = helper.own.set(me.address.clone());
    helper.output.emit(&Event { account: me.name, ..Event::state("connected", "") });
    if let Err(e) = history::fetch(helper, &me.address, newly_linked, now()).await {
        log::warn!("could not fetch the chats: {e}");
    }
    Ok(me.address)
}

pub async fn connect_and_listen<A: Account>(
    helper: Arc<Helper<A>>,
    pool: SenderPoolHandle,
    session: Arc<SessionFile>,
    mut updates: Receiver<UpdatesLike>,
) -> Result<(), String> {
    let own = sign_in(&helper, &mut updates).await?;
    let mut receiver = UpdatesReceiver::create(pool, erase(session.clone()), updates, UpdatesConfiguration { catch_up: true }).await.map_err(|e| e.to_string())?;
    loop {
        let (changes, users, chats) = match receiver.next().await {
            Ok(next) => next,
            Err(e) if is_signed_out(&e) => {
                let _ = session.remove();
                helper.stop(SIGNED_OUT);
                return Ok(());
            }
            Err(e) => return Err(format!("The Telegram connection ended: {e}")),
        };
        helper.account.remember(&users, &chats).await;
        let changes: Vec<_> = changes.into_iter().map(|(change, _)| change).collect();
        helper.output.update(update_of(&changes, &Directory::new(&users, &chats, &own), now()));
        if let Err(e) = receiver.sync_update_state().await {
            log::warn!("could not keep how far the updates go: {e}");
        }
    }
}

/// Whether Telegram no longer accepts this session, as when the user ended it on the phone.
pub fn is_signed_out(e: &InvocationError) -> bool {
    matches!(e, InvocationError::Rpc(rpc) if rpc.code == 401)
}
