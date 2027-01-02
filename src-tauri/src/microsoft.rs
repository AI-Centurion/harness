//! Microsoft: a work, school or personal Microsoft account, signed in to on Microsoft's page in the browser, and called
//! through Microsoft Graph (api.rs). Each service that uses it signs in on its own, asking only for what it needs: one
//! `SignIn` value each, as in google.rs. Outlook (inbox/outlook.rs) is the first; Teams would add another value.

mod account;
pub(crate) mod api;
pub(crate) mod sign_in;
mod token;
#[cfg(test)]
mod tests;

use std::sync::Mutex;

use crate::oauth::{callback::Redirect, keychain::Keychain};
use crate::{with_db, Db};
use api::{send, CallError, Graph};

pub use sign_in::cancel_sign_in;

/// The Application (client) ID of Harness's app in Microsoft Entra. Not a secret: every sign-in link carries it. Empty
/// until the app is registered, which the pull request that added Outlook describes.
const CLIENT_ID: &str = "";

/// Where Microsoft signs people in: `common` takes work and school accounts from any organization, and personal ones.
const AUTHORITY: &str = "https://login.microsoftonline.com/common/oauth2/v2.0";

/// Microsoft takes any port on `localhost` for an app on the user's computer; the path must be the registered one.
const PORTS: [u16; 3] = [53712, 53713, 53714];
static REDIRECT: Redirect = Redirect { service: "Microsoft", activity: "sign-in", ports: &PORTS, path: "/microsoft" };

/// What every sign-in asks for besides its own permissions: a refresh token, so it lasts, and the account's address.
const EVERY_SIGN_IN: [&str; 2] = ["offline_access", "User.Read"];

const REFRESH: &str = "refresh";

/// One sign-in to a Microsoft account, with its own tokens.
pub struct SignIn {
    /// Its page in Settings.
    page: &'static str,
    /// The settings key its account is under (account.rs).
    account_key: &'static str,
    keychain: Keychain,
    /// What it asks for, each with what that gives Harness access to.
    scopes: &'static [(&'static str, &'static str)],
    /// The access token, kept in memory only: Microsoft's are too long for the Keychain's command line.
    access: Mutex<Option<token::Access>>,
}

/// Reading email, marking it read and sending replies. A dev build keeps its tokens apart from the installed app's.
pub(crate) static OUTLOOK: SignIn = SignIn {
    page: "Outlook",
    account_key: "outlook_account",
    keychain: Keychain { item: if cfg!(debug_assertions) { "Harness Outlook (dev)" } else { "Harness Outlook" }, service: "Outlook" },
    scopes: &[("Mail.ReadWrite", "email"), ("Mail.Send", "sending email")],
    access: Mutex::new(None),
};

impl SignIn {
    /// Calls to Microsoft Graph as the signed-in account; an error when signed out.
    pub(crate) fn graph(&self, db: &Db) -> Result<Graph<'static>, CallError> {
        Ok(Graph { token: token::access(self, db)?, send: &send })
    }

    /// Everything it asks Microsoft for, as the `scope` of a sign-in or renewal.
    fn scope(&self) -> String {
        let own = self.scopes.iter().map(|(scope, _)| *scope);
        own.chain(EVERY_SIGN_IN).collect::<Vec<_>>().join(" ")
    }

    /// The signed-in account's address; none when signed out.
    pub(crate) fn email(&self, db: &Db) -> Result<Option<String>, String> {
        with_db(db, |c| account::status(c, self)).map(|s| s.email)
    }
}

fn client_id() -> Result<&'static str, String> {
    choose_client_id(CLIENT_ID)
}

fn choose_client_id(id: &'static str) -> Result<&'static str, String> {
    if id.is_empty() {
        return Err("This build of Harness cannot sign in to Microsoft: it has no Microsoft client ID.".into());
    }
    Ok(id)
}
