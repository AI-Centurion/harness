//! The access token for each call: kept in memory, and renewed with the refresh token in the Keychain when it runs out
//! within five minutes. Microsoft sends a new refresh token with each renewal, which replaces the last.

use std::sync::Mutex;

use ct_codecs::{Base64UrlSafeNoPadding, Decoder, Encoder};
use serde_json::Value;

use super::account;
use super::api::{json, send, Body, CallError, Request};
use super::{client_id, SignIn, AUTHORITY, REFRESH};
use crate::{with_db, Db};

/// Renew this long before the token runs out, in seconds.
const MARGIN: i64 = 5 * 60;

static RENEWING: Mutex<()> = Mutex::new(());

/// An access token, and when it runs out in seconds since 1970.
pub struct Access {
    pub token: String,
    pub expires_at: i64,
}

#[derive(Debug, PartialEq)]
pub struct Tokens {
    pub access: String,
    /// None when Microsoft sent none: the one there stays.
    pub refresh: Option<String>,
    pub expires_in: i64,
    pub scopes: Vec<String>,
}

pub fn access(sign_in: &SignIn, db: &Db) -> Result<String, CallError> {
    let page = sign_in.page;
    let _one = RENEWING.lock().unwrap_or_else(|e| e.into_inner());
    if with_db(db, |c| account::read(c, sign_in))?.is_none() {
        return Err(CallError::SignInEnded(format!("{page} is not connected. Connect it in Settings, under Connections.")));
    }
    if let Some(access) = sign_in.access.lock().unwrap_or_else(|e| e.into_inner()).as_ref().filter(|a| a.expires_at - now() > MARGIN) {
        return Ok(access.token.clone());
    }
    let refresh = read_refresh(sign_in).ok_or_else(|| CallError::SignInEnded(format!("The Microsoft sign-in is not in the Keychain. Sign in again in Settings, under {page}.")))?;
    let renewed = ask(vec![("grant_type", "refresh_token".into()), ("refresh_token", refresh), ("scope", sign_in.scope())]).map_err(|e| match e {
        CallError::SignInEnded(_) => CallError::SignInEnded(format!("The Microsoft sign-in ran out. Sign in again in Settings, under {page}.")),
        e => CallError::Other(format!("The Microsoft sign-in could not be renewed. {}", String::from(e))),
    })?;
    save(sign_in, &renewed)?;
    Ok(renewed.access)
}

/// Trades the code from the sign-in page for tokens.
pub fn exchange(sign_in: &SignIn, code: String, verifier: String, redirect: String) -> Result<Tokens, CallError> {
    ask(vec![("grant_type", "authorization_code".into()), ("code", code), ("code_verifier", verifier), ("redirect_uri", redirect), ("scope", sign_in.scope())])
}

/// Asks for tokens as a public client: with the client ID and no secret.
fn ask(mut fields: Vec<(&'static str, String)>) -> Result<Tokens, CallError> {
    fields.push(("client_id", client_id()?.into()));
    Ok(tokens(&json(&send(&Request { method: "POST", url: format!("{AUTHORITY}/token"), token: None, body: Body::Form(fields) })?)?)?)
}

pub fn tokens(answer: &Value) -> Result<Tokens, String> {
    Ok(Tokens {
        access: answer["access_token"].as_str().ok_or("Microsoft did not send a token.")?.into(),
        refresh: answer["refresh_token"].as_str().map(String::from),
        expires_in: answer["expires_in"].as_i64().unwrap_or(0),
        scopes: answer["scope"].as_str().unwrap_or_default().split(' ').map(String::from).collect(),
    })
}

/// Keeps the access token in memory and the refresh token, when there is a new one, in the Keychain.
pub fn save(sign_in: &SignIn, tokens: &Tokens) -> Result<(), String> {
    if let Some(refresh) = &tokens.refresh {
        sign_in.keychain.save(REFRESH, &for_keychain(refresh)?)?;
    }
    *sign_in.access.lock().unwrap_or_else(|e| e.into_inner()) = Some(Access { token: tokens.access.clone(), expires_at: now() + tokens.expires_in });
    Ok(())
}

/// Forgets the access token and deletes the refresh token.
pub fn delete(sign_in: &SignIn) -> Result<(), String> {
    *sign_in.access.lock().unwrap_or_else(|e| e.into_inner()) = None;
    sign_in.keychain.delete(REFRESH)
}

fn read_refresh(sign_in: &SignIn) -> Option<String> {
    from_keychain(&sign_in.keychain.read(REFRESH)?)
}

/// A refresh token from a personal account can hold characters, such as `!` and `$`, the Keychain's command line does not
/// take; as URL-safe Base64 it holds only letters, digits, `-` and `_`.
pub fn for_keychain(token: &str) -> Result<String, String> {
    Base64UrlSafeNoPadding::encode_to_string(token).map_err(|e| e.to_string())
}

pub fn from_keychain(saved: &str) -> Option<String> {
    String::from_utf8(Base64UrlSafeNoPadding::decode_to_vec(saved, None).ok()?).ok()
}

pub fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}
