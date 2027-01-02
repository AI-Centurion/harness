//! What the tests share: an account answered with made-up data, and an output that keeps what it is given.

use std::collections::VecDeque;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use grammers_client::tl;
use grammers_session::types::PeerId;

use super::made_up;
use crate::account::{Account, LoginStep, PasswordCheck, Sent};
use crate::helper::Helper;
use crate::protocol::Output;

/// A new empty folder for test `name`.
pub fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("harness-telegram-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(folder.join("media")).unwrap();
    folder
}

/// Keeps what is written to it.
#[derive(Clone, Default)]
pub struct Written(Arc<Mutex<Vec<u8>>>);

impl Write for Written {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Written {
    /// Each line written, as JSON.
    pub fn events(&self) -> Vec<serde_json::Value> {
        String::from_utf8(self.0.lock().unwrap().clone()).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect()
    }
}

/// An account that answers from made-up data, and keeps what it was asked.
pub struct MadeUpAccount {
    pub signed_in: AtomicBool,
    /// What each request for a login token gives, in turn.
    pub login_steps: Mutex<VecDeque<LoginStep>>,
    pub password: &'static str,
    pub dialogs: tl::enums::messages::Dialogs,
    pub history: tl::enums::messages::Messages,
    /// What was asked: "send 111 hello", "read 111" and so on. The password is never kept.
    pub asked: Mutex<Vec<String>>,
}

impl Default for MadeUpAccount {
    fn default() -> Self {
        let no_dialogs = tl::types::messages::Dialogs { dialogs: Vec::new(), messages: Vec::new(), chats: Vec::new(), users: Vec::new() };
        let no_messages = tl::types::messages::Messages { messages: Vec::new(), topics: Vec::new(), chats: Vec::new(), users: Vec::new() };
        MadeUpAccount {
            signed_in: AtomicBool::new(false),
            login_steps: Mutex::default(),
            password: "right horse",
            dialogs: no_dialogs.into(),
            history: no_messages.into(),
            asked: Mutex::default(),
        }
    }
}

impl MadeUpAccount {
    fn ask(&self, what: String) {
        self.asked.lock().unwrap().push(what);
    }

    pub fn asked(&self) -> Vec<String> {
        self.asked.lock().unwrap().clone()
    }
}

fn chat_address(chat: PeerId) -> String {
    chat.bot_api_dialog_id_unchecked().to_string()
}

impl Account for MadeUpAccount {
    async fn is_signed_in(&self) -> Result<bool, String> {
        Ok(self.signed_in.load(Ordering::SeqCst))
    }

    async fn ask_login(&self) -> Result<LoginStep, String> {
        self.ask("login".into());
        self.login_steps.lock().unwrap().pop_front().ok_or_else(|| "no more login steps".into())
    }

    async fn password_hint(&self) -> Result<String, String> {
        Ok("a horse".into())
    }

    async fn check_password(&self, password: &str) -> PasswordCheck {
        self.ask("password".into());
        if password == self.password { PasswordCheck::Right } else { PasswordCheck::Wrong }
    }

    async fn me(&self) -> Result<tl::enums::User, String> {
        Ok(made_up::me())
    }

    async fn dialogs(&self) -> Result<tl::enums::messages::Dialogs, String> {
        self.ask("dialogs".into());
        Ok(self.dialogs.clone())
    }

    async fn history(&self, chat: PeerId, limit: i32) -> Result<tl::enums::messages::Messages, String> {
        self.ask(format!("history {} {limit}", chat_address(chat)));
        Ok(self.history.clone())
    }

    async fn remember(&self, users: &[tl::enums::User], chats: &[tl::enums::Chat]) {
        self.ask(format!("remember {} people and {} chats", users.len(), chats.len()));
    }

    async fn send(&self, chat: PeerId, text: &str) -> Result<Sent, String> {
        self.ask(format!("send {} {text}", chat_address(chat)));
        Ok(Sent { id: 77, date: 1_700_000_500 })
    }

    async fn mark_read(&self, chat: PeerId) -> Result<(), String> {
        self.ask(format!("read {}", chat_address(chat)));
        Ok(())
    }

    async fn download(&self, chat: PeerId, message: i32, to: &Path) -> Result<(), String> {
        self.ask(format!("download {} {message}", chat_address(chat)));
        if message == 404 {
            return Err("This message has no file.".into());
        }
        std::fs::write(to, b"file").map_err(|e| e.to_string())
    }

    async fn sign_out(&self) -> Result<(), String> {
        self.ask("sign out".into());
        Ok(())
    }
}

/// A helper on `account` and a new folder for test `name`, what it writes, and whether it ended.
pub fn helper(name: &str, account: MadeUpAccount) -> (Arc<Helper<MadeUpAccount>>, Written, Arc<AtomicBool>) {
    let written = Written::default();
    let ended = Arc::new(AtomicBool::new(false));
    let end = ended.clone();
    let helper = Helper::new(Output::new(written.clone()), account, folder(name), Box::new(move || end.store(true, Ordering::SeqCst)));
    (Arc::new(helper), written, ended)
}
