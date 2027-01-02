//! Signing in with the Google account and pairing with the phone (PROTOCOL.md sections 3 to 5).

pub mod account_configuration;
pub mod bot_check;
pub mod cancel;
pub mod failures;
pub mod linking;
pub mod pairing;
pub mod phone_choice;
pub mod sign_in_gaia;
pub mod ukey2;

use crate::crypto::RefreshKey;

/// What a sign-in keeps between commands.
#[derive(Default)]
pub struct SignInState {
    /// The refresh key of a sign-in waiting for the bot check's answer.
    pub waiting_for_bot_check: Option<RefreshKey>,
    /// The pairing attempt waiting for the phone, to cancel it.
    pub pairing_attempt_id: Option<String>,
    /// The live connection was started for the pairing.
    pub connection_started: bool,
}
