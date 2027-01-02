//! Linking the account with the cookies of Harness's sign-in window: LinkedIn is asked who the member is, which also
//! checks that the session works.

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::account::Account;
use crate::api::Failure;
use crate::api::cookies::{CSRF, SESSION};
use crate::parse::profile::profile;
use crate::session::Session;

pub fn sign_in(account: &Arc<Account>, cookies: &BTreeMap<String, String>) -> Result<(), String> {
    if account.session().is_some() {
        return Err("LinkedIn is already linked.".into());
    }
    let session_cookies: BTreeMap<String, String> = cookies
        .iter()
        .filter(|(name, _)| [SESSION, CSRF].contains(&name.as_str()))
        .map(|(n, v)| (n.clone(), v.clone()))
        .collect();
    if session_cookies.len() < 2 {
        return Err("LinkedIn's sign-in gave no session. Try again.".into());
    }
    account.linkedin.set_cookies(session_cookies);
    let me = account.linkedin.get_json(&account.linkedin.addresses.me()).map_err(|failure| match failure {
        Failure::SignedOut => "LinkedIn did not accept the sign-in. Try again.".into(),
        Failure::SecurityCheck => "LinkedIn wants a security check first. Finish it in the sign-in window, then try again.".into(),
        other => other.reason(),
    })?;
    let me = profile(&me).ok_or("LinkedIn did not say whose account it is.")?;
    account.set_session(Session {
        cookies: account.linkedin.cookies(),
        profile: me.urn,
        account_name: me.name,
        ..Session::default()
    });
    account.output.linked();
    account.start_syncing();
    Ok(())
}
