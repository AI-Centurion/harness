//! Microsoft: a work or school account, signed in to in the browser with authorization code and PKCE, as a public
//! client with no secret. Each service that reads the account has a `SignIn` of its own, with its own permissions and
//! Keychain item, so that none asks for what only another needs: Teams (inbox/teams.rs) now, Outlook later.

mod account;
pub(crate) mod graph;
pub(crate) mod http;
mod refusals;
pub(crate) mod sign_in;
mod token;
#[cfg(test)]
mod tests;

pub use account::Account;

use crate::oauth::{callback::Redirect, keychain::Keychain};
use crate::{with_db, Db};
use graph::Graph;
use http::{send, CallError};

/// The application (client) ID of Harness's app registration at Microsoft Entra. Not a secret: every sign-in link
/// carries it. None until the app is registered, so that no build signs in to an app that is not Harness's.
const CLIENT_ID: Option<&str> = None;

fn client_id() -> Result<&'static str, String> {
    CLIENT_ID.ok_or_else(|| "This build of Harness cannot sign in to Microsoft: it has no Microsoft client ID.".into())
}

/// `organizations`: work and school accounts only, as Microsoft's Teams chats are only there.
const AUTHORITY: &str = "https://login.microsoftonline.com/organizations/oauth2/v2.0";

const PORTS: [u16; 3] = [53695, 53696, 53697];
static REDIRECT: Redirect = Redirect { service: "Microsoft", activity: "sign-in", ports: &PORTS, path: "/microsoft" };

const ACCESS: &str = "access";
const REFRESH: &str = "refresh";

/// One sign-in to a Microsoft account, with its own tokens.
pub struct SignIn {
    /// Its page in Settings.
    page: &'static str,
    /// The settings key its account is under (account.rs).
    account_key: &'static str,
    keychain: Keychain,
    /// The delegated Graph permissions it asks for, each with what that gives Harness access to. The account's name
    /// and address come with the sign-in.
    scopes: &'static [(&'static str, &'static str)],
}

/// Reading, answering and marking read the user's one-to-one and group chats (Chat.ReadWrite), and reading the files
/// shared in them, which are in the sender's OneDrive (Files.Read.All). Neither needs an administrator's approval
/// unless the organization asks for it for every app. A dev build keeps its tokens apart from the installed app's.
pub(crate) static TEAMS: SignIn = SignIn {
    page: "Microsoft Teams",
    account_key: "teams_account",
    keychain: Keychain { item: if cfg!(debug_assertions) { "Harness Microsoft Teams (dev)" } else { "Harness Microsoft Teams" }, service: "Microsoft" },
    scopes: &[("Chat.ReadWrite", "chats"), ("Files.Read.All", "shared files")],
};

impl SignIn {
    /// Calls to Graph as the signed-in account; an error when signed out.
    pub(crate) fn graph(&self, db: &Db) -> Result<Graph<'static>, CallError> {
        Ok(Graph { token: token::access(self, db)?, send: &send })
    }

    /// The signed-in account; none when signed out.
    pub(crate) fn account(&self, db: &Db) -> Result<Option<Account>, String> {
        with_db(db, |c| account::read(c, self))
    }
}
