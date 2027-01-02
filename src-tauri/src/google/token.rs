//! The access token for each call: from the Keychain, renewed first when it runs out within five minutes.

use std::sync::Mutex;

use serde_json::Value;

use super::account::{self, Account};
use super::api::{json, send, Body, CallError, Request};
use super::{client_secret, SignIn, ACCESS, CLIENT_ID, REFRESH};
use crate::{with_db, Db};

const TOKENS: &str = "https://oauth2.googleapis.com/token";
/// Renew this long before the token runs out, in seconds.
const MARGIN: i64 = 5 * 60;

static RENEWING: Mutex<()> = Mutex::new(());

#[derive(Debug, PartialEq)]
pub struct Tokens {
    pub access: String,
    /// None in the answer to a renewal: the one there stays.
    pub refresh: Option<String>,
    pub expires_in: i64,
    pub scopes: Vec<String>,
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
    let refresh = sign_in.keychain.read(REFRESH).ok_or_else(|| CallError::SignInEnded(format!("The Google sign-in is not in the Keychain. Sign in again in Settings, under {page}.")))?;
    let renewed = ask(vec![("grant_type", "refresh_token".into()), ("refresh_token", refresh)])
        .map_err(|e| match e {
            CallError::SignInEnded(_) => CallError::SignInEnded(format!("The Google sign-in ran out. Sign in again in Settings, under {page}.")),
            e => CallError::Other(format!("The Google sign-in could not be renewed. {}", String::from(e))),
        })?;
    save(sign_in, &renewed)?;
    with_db(db, |c| account::save(c, sign_in, &Account { expires_at: now() + renewed.expires_in, ..account }))?;
    Ok(renewed.access)
}

/// Trades the code from the sign-in page for tokens.
pub fn exchange(code: String, verifier: String, redirect: String) -> Result<Tokens, CallError> {
    ask(vec![("grant_type", "authorization_code".into()), ("code", code), ("code_verifier", verifier), ("redirect_uri", redirect)])
}

fn ask(mut fields: Vec<(&'static str, String)>) -> Result<Tokens, CallError> {
    fields.extend([("client_id", CLIENT_ID.into()), ("client_secret", client_secret()?)]);
    Ok(tokens(&json(&send(&Request { method: "POST", url: TOKENS.into(), token: None, body: Body::Form(fields) })?)?)?)
}

pub fn tokens(answer: &Value) -> Result<Tokens, String> {
    Ok(Tokens {
        access: answer["access_token"].as_str().ok_or("Google did not send a token.")?.into(),
        refresh: answer["refresh_token"].as_str().map(String::from),
        expires_in: answer["expires_in"].as_i64().unwrap_or(0),
        scopes: answer["scope"].as_str().unwrap_or_default().split(' ').map(String::from).collect(),
    })
}

pub fn save(sign_in: &SignIn, tokens: &Tokens) -> Result<(), String> {
    sign_in.keychain.save(ACCESS, &tokens.access)?;
    tokens.refresh.as_ref().map_or(Ok(()), |refresh| sign_in.keychain.save(REFRESH, refresh))
}

pub fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}
