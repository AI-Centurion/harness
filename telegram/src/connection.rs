//! Signing in by QR code: the link to show, a new one when it runs out, and the two-step password when the account
//! has one. The password arrives as a command (commands.rs), which tells `Helper::password_accepted`.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use grammers_client::tl;
use grammers_session::updates::UpdatesLike;
use tokio::sync::mpsc::Receiver;

use crate::account::{Account, LoginStep};
use crate::helper::{Helper, LinkStep};
use crate::protocol::Event;

/// A code is shown at least this long, so a clock that is off cannot make the helper ask again and again.
const SHORTEST_WAIT: Duration = Duration::from_secs(5);

pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

/// Shows codes until the account is signed in. `updates`: what Telegram sends, which says when the phone scanned one.
pub async fn link<A: Account>(helper: &Helper<A>, updates: &mut Receiver<UpdatesLike>) -> Result<(), String> {
    loop {
        match helper.account.ask_login().await? {
            LoginStep::Show { link, expires_at } => {
                helper.output.emit(&Event { code: link, ..Event::state("linking", "") });
                let wait = Duration::from_secs(expires_at.saturating_sub(now()).max(0) as u64).max(SHORTEST_WAIT);
                wait_for_scan(updates, wait).await?;
            }
            LoginStep::SignedIn => break,
            LoginStep::PasswordNeeded => {
                let password_hint = helper.account.password_hint().await.unwrap_or_default();
                let waiting = helper.password_accepted.notified();
                helper.set_link_step(LinkStep::Password);
                helper.output.emit(&Event { password_hint, ..Event::state("password", "") });
                waiting.await;
                break;
            }
        }
    }
    helper.set_link_step(LinkStep::SignedIn);
    helper.output.emit(&Event { kind: "linked", ..Event::default() });
    Ok(())
}

/// Waits until Telegram says the login token changed, or for `longest`.
async fn wait_for_scan(updates: &mut Receiver<UpdatesLike>, longest: Duration) -> Result<(), String> {
    let scanned = async {
        loop {
            match updates.recv().await {
                Some(update) if is_login_token_change(&update) => return Ok(()),
                Some(_) => {}
                None => return Err("The Telegram connection ended.".to_string()),
            }
        }
    };
    tokio::time::timeout(longest, scanned).await.unwrap_or(Ok(()))
}

/// Whether `update` says the phone scanned the code, so the token should be asked for again.
pub fn is_login_token_change(update: &UpdatesLike) -> bool {
    let UpdatesLike::Updates(updates) = update else { return false };
    let is_it = |u: &tl::enums::Update| matches!(u, tl::enums::Update::LoginToken);
    match updates {
        tl::enums::Updates::UpdateShort(short) => is_it(&short.update),
        tl::enums::Updates::Updates(all) => all.updates.iter().any(is_it),
        tl::enums::Updates::Combined(all) => all.updates.iter().any(is_it),
        _ => false,
    }
}
