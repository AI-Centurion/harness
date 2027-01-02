//! The access token for each call: from the Keychain, renewed first when it runs out within five minutes. Microsoft
//! sends a new refresh token with each renewal, which takes the old one's place.

use std::sync::Mutex;

use ct_codecs::{Base64UrlSafeNoPadding, Decoder};
use serde_json::Value;

use super::account::{self, Account};
use super::graph::{json, send, Body, CallError, Request};
use super::{client_id, refusals, SignIn, ACCESS, AUTHORITY, REFRESH};
use crate::{with_db, Db};

/// Renew this long before the token runs out, in seconds.
const MARGIN: i64 = 5 * 60;

static RENEWING: Mutex<()> = Mutex::new(());

#[derive(Debug, PartialEq)]
pub struct Tokens {
    pub access: String,
    pub refresh: Option<String>,
    pub expires_in: i64,
    /// The permissions granted, without Graph's address before them.
    pub scopes: Vec<String>,
    /// Who signed in, from the ID token; none in the answer to a renewal.
    pub identity: Option<Identity>,
}

#[derive(Debug, PartialEq, Default)]
pub struct Identity {
    pub name: String,
    pub address: String,
    pub user_id: String,
    pub tenant_id: String,
}

pub fn access(sign_in: &SignIn, db: &Db) -> Result<String, CallError> {
    let page = sign_in.page;
    let _one = RENEWING.lock().unwrap_or_else(|e| e.into_inner());
    let account = with_db(db, |c| account::read(c, sign_in))?.ok_or_else(|| CallError::SignInEnded(format!("{page} is not connected. Connect it in Settings, under Connections.")))?;
    if account.expires_at - now() > MARGIN {
        if let Some(token) = sign_in.keychain.read(ACCESS) {
            return Ok(token);
        }
    }
    let refresh = sign_in.keychain.read(REFRESH).ok_or_else(|| CallError::SignInEnded(format!("The Microsoft sign-in is not in the Keychain. Sign in again in Settings, under {page}.")))?;
    let scopes = scope_list(sign_in);
    let renewed = ask(vec![("grant_type", "refresh_token".into()), ("refresh_token", refresh), ("scope", scopes)]).map_err(|e| match e {
        CallError::SignInEnded(why) => CallError::SignInEnded(format!("The Microsoft sign-in ran out. Sign in again in Settings, under {page}. ({why})")),
        e => CallError::Other(format!("The Microsoft sign-in could not be renewed. {}", String::from(e))),
    })?;
    save(sign_in, &renewed)?;
    with_db(db, |c| account::save(c, sign_in, &Account { expires_at: now() + renewed.expires_in, ..account }))?;
    Ok(renewed.access)
}

/// Trades the code from the sign-in page for tokens.
pub fn exchange(sign_in: &SignIn, code: String, verifier: String, redirect: String) -> Result<Tokens, CallError> {
    let fields = vec![("grant_type", "authorization_code".into()), ("code", code), ("code_verifier", verifier), ("redirect_uri", redirect), ("scope", scope_list(sign_in))];
    ask(fields)
}

/// What the sign-in asks for: its Graph permissions, a refresh token, and who signed in.
pub fn scope_list(sign_in: &SignIn) -> String {
    let scopes: Vec<&str> = sign_in.scopes.iter().map(|(scope, _)| *scope).chain(["offline_access", "openid", "profile"]).collect();
    scopes.join(" ")
}

fn ask(mut fields: Vec<(&'static str, String)>) -> Result<Tokens, CallError> {
    fields.push(("client_id", client_id()?.into()));
    let request = Request { method: "POST", url: format!("{AUTHORITY}/token"), token: None, body: Body::Form(fields) };
    // An organization that wants its administrator's approval may say so only now, as when it withdrew it.
    let known = |why: &str| refusals::known(why).map(|message| CallError::SignInEnded(message.into()));
    let reply = send(&request).map_err(|e| match e {
        CallError::SignInEnded(why) => known(&why).unwrap_or(CallError::SignInEnded(why)),
        CallError::Other(why) => known(&why).unwrap_or(CallError::Other(why)),
        e => e,
    })?;
    Ok(tokens(&json(&reply.body)?)?)
}

pub fn tokens(answer: &Value) -> Result<Tokens, String> {
    let identity = answer["id_token"].as_str().map(identity).transpose()?;
    Ok(Tokens {
        access: answer["access_token"].as_str().ok_or("Microsoft did not send a token.")?.into(),
        refresh: answer["refresh_token"].as_str().map(String::from),
        expires_in: answer["expires_in"].as_i64().unwrap_or(0),
        scopes: answer["scope"].as_str().unwrap_or_default().split(' ').map(|s| s.trim_start_matches("https://graph.microsoft.com/").to_string()).collect(),
        identity,
    })
}

/// Who an ID token says signed in. It came straight from Microsoft over HTTPS, so its signature is not checked.
fn identity(id_token: &str) -> Result<Identity, String> {
    let unreadable = || "Microsoft did not say which account signed in.".to_string();
    let payload = id_token.split('.').nth(1).ok_or_else(unreadable)?;
    let bytes = Base64UrlSafeNoPadding::decode_to_vec(payload, None).map_err(|_| unreadable())?;
    let claims: Value = serde_json::from_slice(&bytes).map_err(|_| unreadable())?;
    let claim = |name: &str| claims[name].as_str().unwrap_or_default().to_string();
    let identity = Identity { name: claim("name"), address: claim("preferred_username"), user_id: claim("oid"), tenant_id: claim("tid") };
    if identity.user_id.is_empty() || identity.tenant_id.is_empty() {
        return Err(unreadable());
    }
    Ok(identity)
}

pub fn save(sign_in: &SignIn, tokens: &Tokens) -> Result<(), String> {
    sign_in.keychain.save(ACCESS, &tokens.access)?;
    tokens.refresh.as_ref().map_or(Ok(()), |refresh| sign_in.keychain.save(REFRESH, refresh))
}

pub fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}
