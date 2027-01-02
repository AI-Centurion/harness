//! The account, as Telegram answers for it through grammers.

use std::path::Path;
use std::sync::Arc;

use ct_codecs::{Base64UrlSafeNoPadding, Encoder};
use grammers_client::{tl, Client, InvocationError, SignInError};
use grammers_client::client::PasswordToken;
use grammers_session::types::{PeerAuth, PeerId, PeerInfo, PeerRef, UpdateState, UpdatesState};
use grammers_session::Session;

use crate::account::{Account, LoginStep, PasswordCheck, Sent};
use crate::session_file::SessionFile;

pub struct TelegramAccount {
    pub client: Client,
    pub session: Arc<SessionFile>,
    pub api_id: i32,
    pub api_hash: String,
}

fn text(e: InvocationError) -> String {
    e.to_string()
}

impl TelegramAccount {
    /// How to reach `chat`, as Telegram last said.
    async fn reach(&self, chat: PeerId) -> Result<PeerRef, String> {
        let found = self.session.peer_ref(chat).await.map_err(|e| e.to_string())?;
        found.ok_or_else(|| "Telegram has not said how to reach this chat yet.".into())
    }

    /// What signing in leaves in the session, as grammers' own sign-in does: this account, and how far updates go.
    async fn finish_login(&self, authorization: tl::enums::auth::Authorization) -> Result<LoginStep, String> {
        let tl::enums::auth::Authorization::Authorization(done) = authorization else {
            return Err("This phone number has no Telegram account yet. Sign up in Telegram's app first.".into());
        };
        if let tl::enums::User::User(me) = &done.user {
            let info = PeerInfo::User { id: me.id, auth: me.access_hash.map(PeerAuth::from_hash), bot: Some(me.bot), is_self: Some(true) };
            self.session.cache_peer(info).await.map_err(|e| e.to_string())?;
        }
        if let Ok(tl::enums::updates::State::State(s)) = self.client.invoke(&tl::functions::updates::GetState {}).await {
            let state = UpdatesState { pts: s.pts, qts: s.qts, date: s.date, seq: s.seq, channels: Vec::new() };
            self.session.set_update_state(UpdateState::All(state)).await.map_err(|e| e.to_string())?;
        }
        Ok(LoginStep::SignedIn)
    }

    async fn login_step(&self, answer: Result<tl::enums::auth::LoginToken, InvocationError>) -> Result<LoginStep, String> {
        match answer {
            Ok(tl::enums::auth::LoginToken::Token(t)) => {
                let token = Base64UrlSafeNoPadding::encode_to_string(&t.token).map_err(|e| e.to_string())?;
                Ok(LoginStep::Show { link: format!("tg://login?token={token}"), expires_at: t.expires.into() })
            }
            Ok(tl::enums::auth::LoginToken::Success(s)) => self.finish_login(s.authorization).await,
            Ok(tl::enums::auth::LoginToken::MigrateTo(_)) => Err("Telegram moved the sign-in twice.".into()),
            Err(e) if e.is("SESSION_PASSWORD_NEEDED") => Ok(LoginStep::PasswordNeeded),
            Err(e) => Err(format!("Telegram refused the sign-in: {e}")),
        }
    }

    async fn password(&self) -> Result<tl::types::account::Password, String> {
        let tl::enums::account::Password::Password(p) = self.client.invoke(&tl::functions::account::GetPassword {}).await.map_err(text)?;
        Ok(p)
    }

    async fn remember_peers(&self, users: &[tl::enums::User], chats: &[tl::enums::Chat]) {
        let usable_user = |u: &&tl::enums::User| matches!(u, tl::enums::User::User(u) if !u.min && u.access_hash.is_some());
        let usable_chat = |c: &&tl::enums::Chat| !matches!(c, tl::enums::Chat::Channel(c) if c.min || c.access_hash.is_none());
        let peers = users.iter().filter(usable_user).map(PeerInfo::from).chain(chats.iter().filter(usable_chat).map(PeerInfo::from)).collect();
        if let Err(e) = self.session.cache_peers(peers).await {
            log::warn!("could not keep how to reach people and chats: {e}");
        }
    }
}

impl Account for TelegramAccount {
    async fn is_signed_in(&self) -> Result<bool, String> {
        self.client.is_authorized().await.map_err(text)
    }

    async fn ask_login(&self) -> Result<LoginStep, String> {
        let export = tl::functions::auth::ExportLoginToken { api_id: self.api_id, api_hash: self.api_hash.clone(), except_ids: Vec::new() };
        let answer = self.client.invoke(&export).await;
        // The account lives in another data centre: the token is taken there, which becomes the session's home.
        if let Ok(tl::enums::auth::LoginToken::MigrateTo(m)) = answer {
            self.session.set_home_dc_id(m.dc_id).await.map_err(|e| e.to_string())?;
            let imported = self.client.invoke_in_dc(m.dc_id, &tl::functions::auth::ImportLoginToken { token: m.token }).await;
            return self.login_step(imported).await;
        }
        self.login_step(answer).await
    }

    async fn password_hint(&self) -> Result<String, String> {
        Ok(self.password().await?.hint.unwrap_or_default())
    }

    async fn check_password(&self, password: &str) -> PasswordCheck {
        let token = match self.password().await {
            Ok(p) => PasswordToken::new(p),
            Err(e) => return PasswordCheck::Failed(e),
        };
        match self.client.check_password(token, password).await {
            Ok(_) => PasswordCheck::Right,
            Err(SignInError::InvalidPassword(_)) => PasswordCheck::Wrong,
            Err(e) => PasswordCheck::Failed(format!("Telegram did not check the password: {e}")),
        }
    }

    async fn me(&self) -> Result<tl::enums::User, String> {
        let asked = tl::functions::users::GetUsers { id: vec![tl::enums::InputUser::UserSelf] };
        self.client.invoke(&asked).await.map_err(text)?.into_iter().next().ok_or_else(|| "Telegram did not say who is signed in.".into())
    }

    async fn dialogs(&self) -> Result<tl::enums::messages::Dialogs, String> {
        let asked = tl::functions::messages::GetDialogs {
            exclude_pinned: false,
            folder_id: None,
            offset_date: 0,
            offset_id: 0,
            offset_peer: tl::enums::InputPeer::Empty,
            limit: 100,
            hash: 0,
        };
        let dialogs = self.client.invoke(&asked).await.map_err(text)?;
        if let tl::enums::messages::Dialogs::Dialogs(tl::types::messages::Dialogs { users, chats, .. })
        | tl::enums::messages::Dialogs::Slice(tl::types::messages::DialogsSlice { users, chats, .. }) = &dialogs
        {
            self.remember_peers(users, chats).await;
        }
        Ok(dialogs)
    }

    async fn history(&self, chat: PeerId, limit: i32) -> Result<tl::enums::messages::Messages, String> {
        let peer = self.reach(chat).await?.into();
        let asked = tl::functions::messages::GetHistory { peer, offset_id: 0, offset_date: 0, add_offset: 0, limit, max_id: 0, min_id: 0, hash: 0 };
        let messages = self.client.invoke(&asked).await.map_err(text)?;
        if let tl::enums::messages::Messages::Messages(tl::types::messages::Messages { users, chats, .. })
        | tl::enums::messages::Messages::Slice(tl::types::messages::MessagesSlice { users, chats, .. })
        | tl::enums::messages::Messages::ChannelMessages(tl::types::messages::ChannelMessages { users, chats, .. }) = &messages
        {
            self.remember_peers(users, chats).await;
        }
        Ok(messages)
    }

    async fn remember(&self, users: &[tl::enums::User], chats: &[tl::enums::Chat]) {
        self.remember_peers(users, chats).await;
    }

    async fn send(&self, chat: PeerId, text: &str) -> Result<Sent, String> {
        let sent = self.client.send_message(self.reach(chat).await?, text).await.map_err(self::text)?;
        let date = match &sent.raw {
            tl::enums::Message::Message(m) => m.date,
            _ => 0,
        };
        Ok(Sent { id: sent.id(), date })
    }

    async fn mark_read(&self, chat: PeerId) -> Result<(), String> {
        self.client.mark_as_read(self.reach(chat).await?).await.map_err(text)
    }

    async fn download(&self, chat: PeerId, message: i32, to: &Path) -> Result<(), String> {
        let found = self.client.get_messages_by_id(self.reach(chat).await?, &[message]).await.map_err(text)?;
        let media = found.into_iter().flatten().next().ok_or("Telegram no longer has this message.")?.media().ok_or("This message has no file.")?;
        self.client.download_media(&media, to).await.map_err(text)
    }

    async fn sign_out(&self) -> Result<(), String> {
        self.client.sign_out().await.map_err(|e| format!("Telegram did not confirm the sign-out: {e}"))?;
        self.session.remove()
    }
}
