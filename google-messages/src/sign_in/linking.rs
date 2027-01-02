//! The steps of linking an account, from the cookies to the confirmed emoji (PROTOCOL.md 3, in its order).

use std::collections::BTreeMap;
use std::sync::atomic::Ordering;
use std::time::Instant;

use serde_json::Value;

use super::account_configuration;
use super::bot_check::{self, BLOCKED};
use super::pairing::{OpeningAnswered, PairingAttempt, send_closing, send_opening};
use super::phone_choice::{candidates, choose};
use super::sign_in_gaia::{keep_sign_in, sign_in_gaia};
use crate::client::{Client, now_millis};
use crate::crypto::{RefreshKey, RequestKeys, random_bytes};
use crate::exchange::Event;
use crate::transport::RelayError;
use crate::wire::JsonFields;

/// How `sign_in` is answered when it does not fail.
pub enum SignInAnswer {
    /// Google wants the bot check: this script for Harness to run.
    BotCheck(String),
    /// The phone answered the opening: the emoji step starts once the answer is sent.
    EmojiStep(OpeningAnswered),
}

/// The account's cookies from Harness's sign-in window.
pub fn sign_in(client: &Client, cookies: BTreeMap<String, String>) -> Result<SignInAnswer, String> {
    if client.paired.load(Ordering::SeqCst) {
        return Err("An account is already linked. Remove it first.".into());
    }
    if !cookies.contains_key("SAPISID") {
        return Err("Google's sign-in cookies are missing. Sign in again.".into());
    }
    client.session().cookies = cookies;
    let configuration = account_configuration::fetch(client)?;
    let refresh_key = RefreshKey::generate();
    {
        let mut session = client.session();
        session.session_id = configuration.device_id;
        session.account = configuration.email;
        session.set_request_keys(&RequestKeys {
            aes: random_bytes(),
            hmac: random_bytes(),
        });
        session.refresh_key = Some(refresh_key.to_json_web_key());
    }
    match sign_in_gaia(client, Some(&refresh_key), None) {
        Err(e) if e.wants_bot_check() => {
            client.sign_in_state().waiting_for_bot_check = Some(refresh_key);
            Ok(SignInAnswer::BotCheck(bot_check::SCRIPT.into()))
        }
        signed_in => start_pairing(client, signed_in).map(SignInAnswer::EmojiStep),
    }
}

/// The bot check script's result: signs in once more with it. A second request for the check is a failure, as
/// Harness runs the script only once.
pub fn sign_in_check(client: &Client, result: &str) -> Result<OpeningAnswered, String> {
    let refresh_key = client
        .sign_in_state()
        .waiting_for_bot_check
        .take()
        .ok_or("No sign-in is waiting for Google's check.")?;
    let answer = bot_check::read_result(result)?;
    match sign_in_gaia(client, Some(&refresh_key), Some(&answer)) {
        Err(e) if e.wants_bot_check() => Err(BLOCKED.into()),
        signed_in => start_pairing(client, signed_in),
    }
}

/// Chooses the phone, opens the live connection and sends the opening.
fn start_pairing(
    client: &Client,
    signed_in: Result<Value, RelayError>,
) -> Result<OpeningAnswered, String> {
    let reply = signed_in.map_err(|e| {
        if e.kind == 7 {
            "This Google account cannot link Harness this way.".into()
        } else {
            e.for_user()
        }
    })?;
    keep_sign_in(client, &reply)?;
    let (saved_phone_id, paired_at) = {
        let session = client.session();
        (session.phone_id, session.paired_at)
    };
    let phone = choose(
        &candidates(JsonFields::new(&reply).message(3)),
        saved_phone_id,
        paired_at,
        now_millis() * 1000,
    )?;
    {
        let mut session = client.session();
        session.destination_id = phone.registration_id.clone();
        session.phone_id = phone.phone_id;
    }
    open_connection(client)?;
    send_opening(client, PairingAttempt::new(), &phone)
}

/// Opens the live connection, once, and waits for the relay to accept it.
fn open_connection(client: &Client) -> Result<(), String> {
    if !std::mem::replace(&mut client.sign_in_state().connection_started, true) {
        crate::live::open(client);
    }
    let started = Instant::now();
    while !client.live.stream_open.load(Ordering::SeqCst) {
        if started.elapsed() > client.timing.pairing_answer || client.is_stopping() {
            return Err("Could not connect to Google Messages. Try again.".into());
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    Ok(())
}

/// Shows the emoji and waits for the user to tap it on the phone. Then the account is linked, or the helper ends
/// with the reason it is not.
pub fn confirm(client: &Client, opened: OpeningAnswered) {
    client.output.emit(Event {
        emoji: opened.emoji.into(),
        ..Event::state("linking", "")
    });
    let confirmed = send_closing(client, &opened.attempt);
    client.sign_in_state().pairing_attempt_id = None;
    match confirmed {
        Ok(()) => finish(client, &opened),
        Err(why) => {
            log::warn!("the pairing failed: {why}");
            client.unlinked(&why);
        }
    }
}

fn finish(client: &Client, opened: &OpeningAnswered) {
    {
        let mut session = client.session();
        session.set_request_keys(&opened.keys);
        session.pairing_attempt_id = opened.attempt.attempt_id.clone();
        session.paired_at = now_millis();
    }
    client.paired.store(true, Ordering::SeqCst);
    client.save_session();
    client.output.linked();
    crate::live::start_running(client, true);
}
