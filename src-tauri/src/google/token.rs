//! The access token for each call: from the Keychain, renewed first when it runs out within five minutes.

use std::sync::Mutex;

use serde_json::Value;

use super::account::{self, Account};
use super::api::{json, send, Body, Request};
use super::{client_secret, ACCESS, CLIENT_ID, KEYCHAIN, REFRESH};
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

pub fn access(db: &Db) -> Result<String, String> {
    let _one = RENEWING.lock().unwrap_or_else(|e| e.into_inner());
    let account = with_db(db, account::read)?.ok_or("Google is not connected. Connect it in Settings, under Connections.")?;
    if account.expires_at - now() > MARGIN {
        if let Some(token) = KEYCHAIN.read(ACCESS) {
            return Ok(token);
        }
    }
    let refresh = KEYCHAIN.read(REFRESH).ok_or("The Google sign-in is not in the Keychain. Sign in again in Settings, under Google.")?;
    let renewed = ask(vec![("grant_type", "refresh_token".into()), ("refresh_token", refresh)])
        .map_err(|e| format!("The Google sign-in could not be renewed. Sign in again in Settings, under Google. {e}"))?;
    save(&renewed)?;
    with_db(db, |c| account::save(c, &Account { expires_at: now() + renewed.expires_in, ..account }))?;
    Ok(renewed.access)
}

/// Trades the code from the sign-in page for tokens.
pub fn exchange(code: String, verifier: String, redirect: String) -> Result<Tokens, String> {
    ask(vec![("grant_type", "authorization_code".into()), ("code", code), ("code_verifier", verifier), ("redirect_uri", redirect)])
}

fn ask(mut fields: Vec<(&'static str, String)>) -> Result<Tokens, String> {
    fields.extend([("client_id", CLIENT_ID.into()), ("client_secret", client_secret()?)]);
    tokens(&json(&send(&Request { method: "POST", url: TOKENS.into(), token: None, body: Body::Form(fields) })?)?)
}

pub fn tokens(answer: &Value) -> Result<Tokens, String> {
    Ok(Tokens {
        access: answer["access_token"].as_str().ok_or("Google did not send a token.")?.into(),
        refresh: answer["refresh_token"].as_str().map(String::from),
        expires_in: answer["expires_in"].as_i64().unwrap_or(0),
        scopes: answer["scope"].as_str().unwrap_or_default().split(' ').map(String::from).collect(),
    })
}

pub fn save(tokens: &Tokens) -> Result<(), String> {
    KEYCHAIN.save(ACCESS, &tokens.access)?;
    tokens.refresh.as_ref().map_or(Ok(()), |refresh| KEYCHAIN.save(REFRESH, refresh))
}

pub fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}
