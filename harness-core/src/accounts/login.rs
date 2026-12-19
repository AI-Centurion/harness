//! The environment a session gets for its account: a Claude token or DeepSeek's variables.

use super::*;

/// The environment variables a session sets, each with its value, or None to unset it.
pub type Env = Vec<(&'static str, Option<String>)>;

/// An account a session starts on: its name (`MAIN` for the main login), its kind, and the variables that sign the
/// session in to it (`env`).
#[derive(Debug, Clone, PartialEq)]
pub struct Login {
    pub account: String,
    pub kind: Kind,
    pub env: Env,
}

impl Login {
    pub fn main() -> Login {
        Login::new(MAIN, Kind::Claude, None)
    }

    /// The login of `account`, of `kind`, with its token or key `secret` (None for the main login).
    pub fn new(account: &str, kind: Kind, secret: Option<&str>) -> Login {
        Login {
            account: account.into(),
            kind,
            env: env(kind, secret),
        }
    }

    /// This login with its API requests sent to the prompt-trimming proxy at the URL `proxy` gives (proxy.rs): a
    /// Claude login's, when `proxy` gives one; a DeepSeek login as it is.
    pub fn through_proxy(mut self, proxy: impl FnOnce() -> Option<String>) -> Login {
        if self.kind == Kind::Claude {
            if let Some(url) = proxy() {
                self.env
                    .iter_mut()
                    .filter(|(name, _)| *name == "ANTHROPIC_BASE_URL")
                    .for_each(|(_, value)| *value = Some(url.clone()));
            }
        }
        self
    }

    /// Sets and unsets `env` on `cmd`.
    pub fn apply(&self, cmd: &mut Command) {
        for (name, value) in &self.env {
            match value {
                Some(v) => cmd.env(name, v),
                None => cmd.env_remove(name),
            };
        }
    }
}

/// The session's account kind, set for a DeepSeek session only; usage.rs writes no usage for one.
pub const KIND_VAR: &str = "HARNESS_ACCOUNT_KIND";
pub(super) const DEEPSEEK_URL: &str = "https://api.deepseek.com/anthropic";
/// DeepSeek's models (api-docs.deepseek.com, "Anthropic API"): opus and fable run on the first, sonnet, haiku and
/// subagents on the second.
pub(super) const DEEPSEEK_PRO: &str = "deepseek-v4-pro";
pub(super) const DEEPSEEK_FLASH: &str = "deepseek-flash";
/// The variables a DeepSeek session sets, which every other session unsets so none comes from the parent's environment.
pub(super) const DEEPSEEK_VARS: [&str; 8] = [
    "ANTHROPIC_BASE_URL",
    "ANTHROPIC_AUTH_TOKEN",
    "ANTHROPIC_DEFAULT_FABLE_MODEL",
    "ANTHROPIC_DEFAULT_OPUS_MODEL",
    "ANTHROPIC_DEFAULT_SONNET_MODEL",
    "ANTHROPIC_DEFAULT_HAIKU_MODEL",
    "CLAUDE_CODE_SUBAGENT_MODEL",
    KIND_VAR,
];

/// The variables that sign a session in: for a DeepSeek account with its API key `secret`, DeepSeek's base URL, the key
/// and the model map, with no Claude token or Anthropic key, which would be sent to DeepSeek; for a Claude account
/// with its token `secret`, or the main login with none, the token or no token, and none of DeepSeek's variables.
/// Claude Code reads `ANTHROPIC_DEFAULT_FABLE_MODEL` for `--model fable`, so a fable item needs no other model.
pub(super) fn env(kind: Kind, secret: Option<&str>) -> Env {
    let set = |name, value: &str| (name, Some(value.to_string()));
    match (kind, secret) {
        (Kind::DeepSeek, Some(key)) => vec![
            set("ANTHROPIC_BASE_URL", DEEPSEEK_URL),
            set("ANTHROPIC_AUTH_TOKEN", key),
            set("ANTHROPIC_DEFAULT_FABLE_MODEL", DEEPSEEK_PRO),
            set("ANTHROPIC_DEFAULT_OPUS_MODEL", DEEPSEEK_PRO),
            set("ANTHROPIC_DEFAULT_SONNET_MODEL", DEEPSEEK_FLASH),
            set("ANTHROPIC_DEFAULT_HAIKU_MODEL", DEEPSEEK_FLASH),
            set("CLAUDE_CODE_SUBAGENT_MODEL", DEEPSEEK_FLASH),
            set(KIND_VAR, "deepseek"),
            ("CLAUDE_CODE_OAUTH_TOKEN", None),
            ("ANTHROPIC_API_KEY", None),
            ("ANTHROPIC_MODEL", None),
        ],
        (_, token) => std::iter::once(("CLAUDE_CODE_OAUTH_TOKEN", token.map(String::from)))
            .chain(DEEPSEEK_VARS.map(|v| (v, None)))
            .collect(),
    }
}

/// The login a session on this Mac starts on: `direct_login`'s, through the prompt-trimming proxy when its switch is
/// on (proxy.rs).
pub fn login(db: &crate::Db, account: &str) -> Result<Login, String> {
    let login = direct_login(db, account)?;
    Ok(if crate::with_db(db, crate::proxy::enabled)? {
        login.through_proxy(crate::proxy::ensure)
    } else {
        login
    })
}

/// The login of `account`, straight to the API: the main login's for `MAIN`, else the saved account's, its kind read
/// from the database and its secret from the Keychain. The database is let go first, as the Keychain can wait on the
/// user. A cloud session takes it, as it does not run on this Mac.
pub fn direct_login(db: &crate::Db, account: &str) -> Result<Login, String> {
    let kind = crate::with_db(db, |c| kind(c, account))?;
    login_as(account, kind)
}

pub(super) fn login_as(account: &str, kind: Kind) -> Result<Login, String> {
    if account == MAIN {
        return Ok(Login::main());
    }
    Ok(Login::new(account, kind, Some(&secret(account, kind)?)))
}
