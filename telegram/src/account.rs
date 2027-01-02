//! What the helper asks of Telegram. `TelegramAccount` (telegram_account.rs) asks Telegram; the tests answer with
//! made-up data.

use std::future::Future;
use std::path::Path;

use grammers_client::tl;
use grammers_session::types::PeerId;

/// Where signing in by QR code stands after asking Telegram.
#[derive(Debug, PartialEq)]
pub enum LoginStep {
    /// Show this `tg://login` link as a QR code until `expires_at`, seconds since 1970.
    Show { link: String, expires_at: i64 },
    /// The phone accepted the code and the account has no two-step password: signed in.
    SignedIn,
    /// The phone accepted the code; the account's two-step password is needed.
    PasswordNeeded,
}

#[derive(Debug, PartialEq)]
pub enum PasswordCheck {
    Right,
    Wrong,
    Failed(String),
}

/// A message this account sent: its ID and when, in seconds since 1970.
pub struct Sent {
    pub id: i32,
    pub date: i32,
}

pub trait Account: Send + Sync + 'static {
    fn is_signed_in(&self) -> impl Future<Output = Result<bool, String>> + Send;
    /// Asks for a login token, or whether the last one was accepted.
    fn ask_login(&self) -> impl Future<Output = Result<LoginStep, String>> + Send;
    fn password_hint(&self) -> impl Future<Output = Result<String, String>> + Send;
    fn check_password(&self, password: &str) -> impl Future<Output = PasswordCheck> + Send;
    fn me(&self) -> impl Future<Output = Result<tl::enums::User, String>> + Send;
    /// The newest chats, with their last messages and the people and chats they name.
    fn dialogs(&self) -> impl Future<Output = Result<tl::enums::messages::Dialogs, String>> + Send;
    /// The chat's newest `limit` messages.
    fn history(&self, chat: PeerId, limit: i32) -> impl Future<Output = Result<tl::enums::messages::Messages, String>> + Send;
    /// Keeps what Telegram needs to reach these people and chats later.
    fn remember(&self, users: &[tl::enums::User], chats: &[tl::enums::Chat]) -> impl Future<Output = ()> + Send;
    fn send(&self, chat: PeerId, text: &str) -> impl Future<Output = Result<Sent, String>> + Send;
    fn mark_read(&self, chat: PeerId) -> impl Future<Output = Result<(), String>> + Send;
    /// Saves the file of message `message` in `chat` at `to`.
    fn download(&self, chat: PeerId, message: i32, to: &Path) -> impl Future<Output = Result<(), String>> + Send;
    /// Ends this sign-in at Telegram and deletes the session.
    fn sign_out(&self) -> impl Future<Output = Result<(), String>> + Send;
}
