//! Extra accounts: Claude accounts, and DeepSeek accounts. Their names live in the
//! settings table; their secrets (a Claude token from `claude setup-token`, or a DeepSeek API key) live only in the
//! macOS Keychain, written and read through `/usr/bin/security` with the secret on its stdin or stdout, never on a
//! command line, where other processes could read it. No Tauri.

use std::collections::HashMap;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::db;

const SECURITY: &str = "/usr/bin/security";

#[cfg(test)]
thread_local! {
    /// The program tests run in place of `security`, so they never touch the Keychain.
    static FAKE_SECURITY: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

/// The Keychain's command-line tool: `/usr/bin/security`, or in a test the fake it set.
fn security() -> String {
    #[cfg(test)]
    if let Some(fake) = FAKE_SECURITY.with(|f| f.borrow().clone()) {
        return fake;
    }
    SECURITY.to_string()
}
/// Settings key of the saved names, a JSON array in the order they were added.
const NAMES: &str = "claude_accounts";
/// Settings key of the saved accounts' kinds, a JSON object of name to kind; a name not in it is a Claude account.
const KINDS: &str = "claude_account_kinds";
/// Settings key of the paused names, a JSON array: saved accounts Automatic skips.
const PAUSED: &str = "claude_accounts_paused";
/// Settings key of the switch thresholds, a JSON object of Claude account name (`MAIN` included) to the percent of a
/// usage window at which Automatic moves on from it; a name not in it switches at `DEFAULT_THRESHOLD`.
const THRESHOLDS: &str = "claude_account_thresholds";
/// The percent used at which Automatic moves on from an account whose threshold was never set.
pub const DEFAULT_THRESHOLD: f64 = 95.0;
/// The main login where an account name is expected (`tmux::start_worker`, usage.rs); a name cannot hold `@`.
pub const MAIN: &str = "@main";
/// The choice that means: the first account in `order` with usage left (see `pick`).
pub const AUTO: &str = "@auto";

impl db::Project {
    /// What `pick` starts its sessions on: Automatic when it is on for the project, else its saved account.
    pub fn choice(&self) -> Option<&str> {
        if self.automatic { Some(AUTO) } else { self.account.as_deref() }
    }
}

/// What a saved account signs in to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    #[default]
    Claude,
    /// DeepSeek's Anthropic-compatible API. It reports no usage windows, so Automatic never sees it at a threshold.
    DeepSeek,
}

impl Kind {
    /// The Keychain service its secrets are saved under.
    fn service(self) -> &'static str {
        match self {
            Kind::Claude => "dev.harness.desktop.claude-token",
            Kind::DeepSeek => "dev.harness.desktop.deepseek-key",
        }
    }

    /// The provider's name, for messages.
    fn label(self) -> &'static str {
        match self {
            Kind::Claude => "Claude",
            Kind::DeepSeek => "DeepSeek",
        }
    }

    /// What its secret is called, for messages.
    fn secret_name(self) -> &'static str {
        match self {
            Kind::Claude => "token",
            Kind::DeepSeek => "API key",
        }
    }
}

/// Automatic's order: the main login, then every saved account not paused, Claude and DeepSeek, as Settings lists
/// them.
pub fn order(c: &Connection) -> Result<Vec<String>, String> {
    let paused = paused(c)?;
    let unpaused = names(c)?.into_iter().filter(|n| !paused.contains(n));
    Ok(std::iter::once(MAIN.to_string()).chain(unpaused).collect())
}

/// The main login, then every saved Claude account, paused or not: the accounts with usage limits and switch thresholds.
pub fn claude_order(c: &Connection) -> Result<Vec<String>, String> {
    let claude = saved(c)?.into_iter().filter(|s| s.kind == Kind::Claude).map(|s| s.name);
    Ok(std::iter::once(MAIN.to_string()).chain(claude).collect())
}

/// The account a project's session starts on for its saved choice (`None` or "" for the main login): for Automatic,
/// the first in `order` below its switch threshold, or when none is, the one whose usage comes back first.
pub fn pick(c: &Connection, choice: Option<&str>, usage: &Path) -> Result<String, String> {
    Ok(match choice.filter(|a| !a.is_empty()) {
        None => MAIN.into(),
        Some(AUTO) => {
            let now = crate::usage::now();
            let order = order(c)?;
            let thresholds = thresholds(c)?;
            let until = |a: &String| crate::usage::limited_until(usage, a, now, thresholds.of(a));
            match order.iter().find(|a| until(*a).is_none()) {
                Some(a) => a.clone(),
                None => order.iter().min_by_key(|a| until(*a)).cloned().unwrap_or_else(|| MAIN.into()),
            }
        }
        Some(name) => name.into(),
    })
}

/// `pick`'s account, or the main login when that is a DeepSeek account: for cloud sessions, which run on Anthropic's
/// servers under a claude.ai login and cannot be pointed at DeepSeek's API.
pub fn pick_claude(c: &Connection, choice: Option<&str>, usage: &Path) -> Result<String, String> {
    let account = pick(c, choice, usage)?;
    Ok(if kind(c, &account)? == Kind::DeepSeek { MAIN.into() } else { account })
}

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
        Login { account: account.into(), kind, env: env(kind, secret) }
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
const DEEPSEEK_URL: &str = "https://api.deepseek.com/anthropic";
/// DeepSeek's models (api-docs.deepseek.com, "Anthropic API"): opus and fable run on the first, sonnet, haiku and
/// subagents on the second.
const DEEPSEEK_PRO: &str = "deepseek-v4-pro";
const DEEPSEEK_FLASH: &str = "deepseek-flash";
/// The variables a DeepSeek session sets, which every other session unsets so none comes from the parent's environment.
const DEEPSEEK_VARS: [&str; 8] = [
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
fn env(kind: Kind, secret: Option<&str>) -> Env {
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
        (_, token) => std::iter::once(("CLAUDE_CODE_OAUTH_TOKEN", token.map(String::from))).chain(DEEPSEEK_VARS.map(|v| (v, None))).collect(),
    }
}

/// The login of `account`: the main login's for `MAIN`, else the saved account's, its kind read from the database and
/// its secret from the Keychain. The database is let go first, as the Keychain can wait on the user.
pub fn login(db: &crate::Db, account: &str) -> Result<Login, String> {
    let kind = crate::with_db(db, |c| kind(c, account))?;
    login_as(account, kind)
}

fn login_as(account: &str, kind: Kind) -> Result<Login, String> {
    if account == MAIN {
        return Ok(Login::main());
    }
    Ok(Login::new(account, kind, Some(&secret(account, kind)?)))
}

/// A saved account as Settings lists it.
#[derive(Debug, PartialEq, Serialize)]
pub struct Saved {
    pub name: String,
    pub kind: Kind,
}

/// The saved accounts with their kinds, oldest first.
pub fn saved(c: &Connection) -> Result<Vec<Saved>, String> {
    let kinds = kinds(c)?;
    Ok(names(c)?.into_iter().map(|name| Saved { kind: kinds.get(&name).copied().unwrap_or_default(), name }).collect())
}

/// Each saved account's kind, by name; a name not in it is a Claude account.
pub fn kinds(c: &Connection) -> Result<HashMap<String, Kind>, String> {
    let saved = db::get_setting(c, KINDS)?;
    Ok(saved.map(|v| serde_json::from_str(&v).map_err(|e| e.to_string())).transpose()?.unwrap_or_default())
}

/// `account`'s kind: Claude for the main login and for a name saved without one.
pub fn kind(c: &Connection, account: &str) -> Result<Kind, String> {
    Ok(kinds(c)?.get(account).copied().unwrap_or_default())
}

fn set_kind(c: &Connection, name: &str, kind: Option<Kind>) -> Result<(), String> {
    let mut all = kinds(c)?;
    match kind {
        Some(Kind::DeepSeek) => all.insert(name.into(), Kind::DeepSeek),
        _ => all.remove(name),
    };
    db::set_setting(c, KINDS, &serde_json::to_string(&all).map_err(|e| e.to_string())?)
}

pub fn names(c: &Connection) -> Result<Vec<String>, String> {
    let saved = db::get_setting(c, NAMES)?;
    Ok(saved.map(|v| serde_json::from_str(&v).map_err(|e| e.to_string())).transpose()?.unwrap_or_default())
}

fn save_names(c: &Connection, names: &[String]) -> Result<(), String> {
    db::set_setting(c, NAMES, &serde_json::to_string(names).map_err(|e| e.to_string())?)
}

/// Names of the saved accounts that Automatic skips.
pub fn paused(c: &Connection) -> Result<Vec<String>, String> {
    let saved = db::get_setting(c, PAUSED)?;
    Ok(saved.map(|v| serde_json::from_str(&v).map_err(|e| e.to_string())).transpose()?.unwrap_or_default())
}

/// Pauses or resumes a saved account. The main login cannot be paused, so Automatic always has an account.
pub fn set_paused(c: &Connection, name: &str, on: bool) -> Result<(), String> {
    if !names(c)?.iter().any(|n| n == name) {
        return Err(format!("There is no saved account named {name}."));
    }
    let mut list: Vec<String> = paused(c)?.into_iter().filter(|n| n != name).collect();
    if on {
        list.push(name.to_string());
    }
    db::set_setting(c, PAUSED, &serde_json::to_string(&list).map_err(|e| e.to_string())?)
}

/// Each Claude account's switch threshold, as saved; `of` gives the default for an account never set.
#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Thresholds(HashMap<String, f64>);

impl Thresholds {
    /// The percent used at which Automatic moves on from `account`.
    pub fn of(&self, account: &str) -> f64 {
        self.0.get(account).copied().unwrap_or(DEFAULT_THRESHOLD)
    }
}

pub fn thresholds(c: &Connection) -> Result<Thresholds, String> {
    let saved = db::get_setting(c, THRESHOLDS)?;
    Ok(saved.map(|v| serde_json::from_str(&v).map_err(|e| e.to_string())).transpose()?.unwrap_or_default())
}

/// Every Claude account's switch threshold, the main login's included, by name, defaults filled in, for Settings.
pub fn all_thresholds(c: &Connection) -> Result<HashMap<String, f64>, String> {
    let saved = thresholds(c)?;
    Ok(claude_order(c)?.into_iter().map(|n| (n.clone(), saved.of(&n))).collect())
}

/// Saves the percent, kept to 1 to 100, at which Automatic moves on from Claude account `name` (`MAIN` for the main
/// login). `None` forgets it, for a removed account.
fn save_threshold(c: &Connection, name: &str, percent: Option<f64>) -> Result<(), String> {
    let mut all = thresholds(c)?;
    match percent {
        Some(p) => all.0.insert(name.into(), p.clamp(1.0, 100.0)),
        None => all.0.remove(name),
    };
    db::set_setting(c, THRESHOLDS, &serde_json::to_string(&all).map_err(|e| e.to_string())?)
}

/// Sets Claude account `name`'s switch threshold to `percent`, kept to 1 to 100.
pub fn set_threshold(c: &Connection, name: &str, percent: f64) -> Result<(), String> {
    if !claude_order(c)?.iter().any(|n| n == name) {
        return Err(format!("There is no Claude account named {name}."));
    }
    if !percent.is_finite() {
        return Err("Give the switch threshold as a percent from 1 to 100.".into());
    }
    save_threshold(c, name, Some(percent))
}

/// Trims `name` and checks it is 1 to 32 letters, digits, `-`, `_` or `.`, so it needs no quoting in the
/// `security` command it is written into.
fn validate_name(name: &str) -> Result<&str, String> {
    let name = name.trim();
    if name.is_empty() || name.len() > 32 || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b)) {
        return Err("Give the account a name of 1 to 32 letters, digits, \"-\", \"_\" or \".\", with no spaces.".into());
    }
    Ok(name)
}

/// Trims `secret` and checks it looks like one of `kind`'s: a Claude token is 20 to 500 of the characters tokens are
/// made of, a DeepSeek API key 20 to 200 letters, digits, `-` or `_`. The error never contains the secret.
fn validate_secret(kind: Kind, secret: &str) -> Result<&str, String> {
    let secret = secret.trim();
    let (max, extra, hint): (_, &[u8], _) = match kind {
        Kind::Claude => (500, b"-_.~+/=", "the whole token `claude setup-token` prints"),
        Kind::DeepSeek => (200, b"-_", "the whole API key DeepSeek's platform shows when you create it"),
    };
    if secret.is_empty() {
        return Err(format!("Paste the {}.", kind.secret_name()));
    }
    if !(20..=max).contains(&secret.len()) || !secret.bytes().all(|b| b.is_ascii_alphanumeric() || extra.contains(&b)) {
        return Err(format!("That does not look like a {} {}. Copy {hint}, and nothing else.", kind.label(), kind.secret_name()));
    }
    Ok(secret)
}

/// Saves `secret`, a Claude token or a DeepSeek API key as `kind` says, in the Keychain under `name`, then adds
/// `name` to the list.
pub fn add(c: &Connection, name: &str, kind: Kind, secret: &str) -> Result<(), String> {
    let name = validate_name(name)?;
    let token = validate_secret(kind, secret)?;
    let mut list = names(c)?;
    if list.iter().any(|n| n.eq_ignore_ascii_case(name)) {
        return Err(format!("There is already an account named {name}."));
    }
    // `-i` reads commands from stdin. Output is dropped: an error from `security` could quote the line.
    let mut child = Command::new(security())
        .arg("-i")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Could not run {}: {e}", security()))?;
    // -U replaces an item a removal left behind.
    let line = format!("add-generic-password -U -s \"{}\" -a \"{name}\" -w \"{token}\"\n", kind.service());
    let written = child.stdin.take().map(|mut s| s.write_all(line.as_bytes()));
    let ok = child.wait().map(|s| s.success()).unwrap_or(false);
    if !ok || !matches!(written, Some(Ok(()))) {
        return Err(format!("The Keychain did not save the {}.", kind.secret_name()));
    }
    set_kind(c, name, Some(kind))?;
    list.push(name.to_string());
    save_names(c, &list)
}

/// Deletes the token from the Keychain and the name from the list. Refused while a project uses the account.
pub fn remove(c: &Connection, name: &str) -> Result<(), String> {
    refuse_if_in_use(c, name)?;
    delete_secret(name, kind(c, name)?)?;
    if paused(c)?.iter().any(|n| n == name) {
        set_paused(c, name, false)?;
    }
    save_threshold(c, name, None)?;
    set_kind(c, name, None)?;
    let list: Vec<String> = names(c)?.into_iter().filter(|n| n != name).collect();
    save_names(c, &list)
}

/// An error naming the projects, archived ones included, that run on account `name`; Ok when none do.
fn refuse_if_in_use(c: &Connection, name: &str) -> Result<(), String> {
    let users: Vec<String> = db::list_projects(c, true)?
        .into_iter()
        .filter(|p| p.account.as_deref() == Some(name))
        .map(|p| p.name)
        .collect();
    if users.is_empty() {
        return Ok(());
    }
    Err(format!(
        "{} use{} this account. Switch {} to another account in the project's settings first.",
        users.join(", "),
        if users.len() == 1 { "s" } else { "" },
        if users.len() == 1 { "it" } else { "them" },
    ))
}

/// Deletes account `name`'s secret from the Keychain. A secret already gone counts as deleted.
fn delete_secret(name: &str, kind: Kind) -> Result<(), String> {
    let out = Command::new(security())
        .args(["delete-generic-password", "-s", kind.service(), "-a", name])
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("Could not run {}: {e}", security()))?;
    // 44: no such item, which is the state wanted.
    if !out.status.success() && out.status.code() != Some(44) {
        return Err(format!("The Keychain did not delete the {}.", kind.secret_name()));
    }
    Ok(())
}

/// The account's token or API key, read from the Keychain; an error naming the account if it is not there.
fn secret(name: &str, kind: Kind) -> Result<String, String> {
    let missing = || {
        format!(
            "The {} of the {} account {name} is not in the Keychain, so the session was not started. \
             Switch the project to another account in its settings, or remove the account in Settings and add it again.",
            kind.secret_name(),
            kind.label()
        )
    };
    let out = Command::new(security())
        .args(["find-generic-password", "-s", kind.service(), "-a", name, "-w"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map_err(|_| missing())?;
    let token = String::from_utf8(out.stdout).map_err(|_| missing())?;
    // Checked again because it goes into a tmux command (see `tmux::set_account`) and the item may have been edited.
    if !out.status.success() {
        return Err(missing());
    }
    validate_secret(kind, &token).map(String::from).map_err(|_| missing())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A made-up DeepSeek key, built at run time so secret scanners do not take it for a real one.
    fn fake_key() -> String {
        format!("sk-{}", "0123456789abcdef".repeat(2))
    }

    /// Makes `security` a script, for this test's thread, that writes its arguments and stdin to the file returned and
    /// exits with `code`.
    fn fake_security(code: i32) -> std::path::PathBuf {
        use std::os::unix::fs::PermissionsExt;
        static RUN: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = RUN.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("harness-security-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let log = dir.join("log");
        let script = dir.join("security");
        std::fs::write(&script, format!("#!/bin/sh\necho \"$@\" > '{}'\ncat >> '{}'\nexit {code}\n", log.display(), log.display())).unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        FAKE_SECURITY.with(|f| *f.borrow_mut() = Some(script.display().to_string()));
        log
    }

    fn missing_security() {
        FAKE_SECURITY.with(|f| *f.borrow_mut() = Some("/nonexistent/security".into()));
    }

    #[test]
    fn adding_a_claude_account_saves_its_token_under_the_claude_service() {
        let c = db::open(":memory:").unwrap();
        let log = fake_security(0);
        let token = "sk-ant-oat01-0123456789abcdef";
        add(&c, " work ", Kind::Claude, &format!("{token}\n")).unwrap();
        assert_eq!(
            std::fs::read_to_string(&log).unwrap(),
            format!("-i\nadd-generic-password -U -s \"dev.harness.desktop.claude-token\" -a \"work\" -w \"{token}\"\n")
        );
        assert_eq!(saved(&c).unwrap(), [Saved { name: "work".into(), kind: Kind::Claude }]);
        assert_eq!(db::get_setting(&c, KINDS).unwrap().as_deref(), Some("{}"));
    }

    #[test]
    fn adding_a_deepseek_account_saves_its_key_under_the_deepseek_service() {
        let c = db::open(":memory:").unwrap();
        save_names(&c, &["a".into()]).unwrap();
        let log = fake_security(0);
        add(&c, "ds", Kind::DeepSeek, &fake_key()).unwrap();
        assert_eq!(
            std::fs::read_to_string(&log).unwrap(),
            format!("-i\nadd-generic-password -U -s \"dev.harness.desktop.deepseek-key\" -a \"ds\" -w \"{}\"\n", fake_key())
        );
        assert_eq!(saved(&c).unwrap(), [Saved { name: "a".into(), kind: Kind::Claude }, Saved { name: "ds".into(), kind: Kind::DeepSeek }]);
    }

    #[test]
    fn add_refuses_a_bad_name_a_bad_secret_or_a_name_taken_in_any_case_before_the_keychain() {
        let c = db::open(":memory:").unwrap();
        save_names(&c, &["work".into()]).unwrap();
        let log = fake_security(0);
        assert_eq!(
            add(&c, "a b", Kind::DeepSeek, &fake_key()),
            Err("Give the account a name of 1 to 32 letters, digits, \"-\", \"_\" or \".\", with no spaces.".into())
        );
        assert_eq!(add(&c, "ds", Kind::DeepSeek, ""), Err("Paste the API key.".into()));
        assert_eq!(add(&c, "WORK", Kind::DeepSeek, &fake_key()), Err("There is already an account named WORK.".into()));
        assert!(!log.exists());
        assert_eq!(names(&c).unwrap(), ["work"]);
    }

    #[test]
    fn add_saves_nothing_when_the_keychain_refuses_or_cannot_be_run() {
        let c = db::open(":memory:").unwrap();
        fake_security(1);
        assert_eq!(add(&c, "ds", Kind::DeepSeek, &fake_key()), Err("The Keychain did not save the API key.".into()));
        assert_eq!(add(&c, "a", Kind::Claude, "sk-ant-oat01-0123456789abcdef"), Err("The Keychain did not save the token.".into()));
        missing_security();
        let err = add(&c, "ds", Kind::DeepSeek, &fake_key()).unwrap_err();
        assert!(err.starts_with("Could not run /nonexistent/security: "), "{err}");
        assert_eq!(names(&c).unwrap(), Vec::<String>::new());
        assert_eq!(db::get_setting(&c, KINDS).unwrap(), None);
    }

    #[test]
    fn removing_an_account_deletes_its_secret_and_forgets_its_name_kind_and_pause() {
        let c = with_deepseek();
        set_paused(&c, "a", true).unwrap();
        let log = fake_security(0);
        remove(&c, "ds").unwrap();
        assert_eq!(std::fs::read_to_string(&log).unwrap(), "delete-generic-password -s dev.harness.desktop.deepseek-key -a ds\n");
        assert_eq!(saved(&c).unwrap(), [Saved { name: "a".into(), kind: Kind::Claude }]);
        assert_eq!(db::get_setting(&c, KINDS).unwrap().as_deref(), Some("{}"));
        assert_eq!(paused(&c).unwrap(), ["a"]);
        remove(&c, "a").unwrap();
        assert_eq!(std::fs::read_to_string(&log).unwrap(), "delete-generic-password -s dev.harness.desktop.claude-token -a a\n");
        assert_eq!(names(&c).unwrap(), Vec::<String>::new());
        assert_eq!(paused(&c).unwrap(), Vec::<String>::new());
    }

    #[test]
    fn removing_an_account_whose_secret_is_already_gone_still_forgets_it() {
        let c = with_deepseek();
        fake_security(44);
        remove(&c, "ds").unwrap();
        assert_eq!(names(&c).unwrap(), ["a"]);
    }

    #[test]
    fn remove_keeps_the_account_when_the_keychain_refuses_or_cannot_be_run() {
        let c = with_deepseek();
        fake_security(1);
        assert_eq!(remove(&c, "ds"), Err("The Keychain did not delete the API key.".into()));
        assert_eq!(remove(&c, "a"), Err("The Keychain did not delete the token.".into()));
        missing_security();
        let err = remove(&c, "ds").unwrap_err();
        assert!(err.starts_with("Could not run /nonexistent/security: "), "{err}");
        assert_eq!(saved(&c).unwrap(), [Saved { name: "a".into(), kind: Kind::Claude }, Saved { name: "ds".into(), kind: Kind::DeepSeek }]);
    }

    #[test]
    fn remove_refuses_an_account_a_project_runs_on_and_names_the_projects() {
        let c = with_deepseek();
        let log = fake_security(0);
        let p = db::create_project(&c, "Billing").unwrap();
        db::set_setting(&c, &db::account_key(&p.id), "ds").unwrap();
        assert_eq!(
            remove(&c, "ds"),
            Err("Billing uses this account. Switch it to another account in the project's settings first.".into())
        );
        let q = db::create_project(&c, "Web").unwrap();
        db::set_setting(&c, &db::account_key(&q.id), "ds").unwrap();
        db::archive_project(&c, &q.id).unwrap();
        assert_eq!(
            remove(&c, "ds"),
            Err("Web, Billing use this account. Switch them to another account in the project's settings first.".into())
        );
        assert!(!log.exists());
        assert_eq!(names(&c).unwrap(), ["a", "ds"]);
    }

    #[test]
    fn a_paused_account_leaves_the_order_but_not_the_full_list() {
        let c = db::open(":memory:").unwrap();
        save_names(&c, &["a".into(), "b".into()]).unwrap();
        set_paused(&c, "a", true).unwrap();
        assert_eq!(order(&c).unwrap(), [MAIN, "b"]);
        assert_eq!(claude_order(&c).unwrap(), [MAIN, "a", "b"]);
        assert!(set_paused(&c, MAIN, true).is_err());
        set_paused(&c, "a", false).unwrap();
        assert_eq!(order(&c).unwrap(), [MAIN, "a", "b"]);
    }

    /// A usage folder of its own for test `name`, where `used` records each account's five-hour window as that percent used.
    fn usage_at(name: &str, used: &[(&str, f64)]) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("harness-thresholds-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let later = crate::usage::now() + 1000;
        for (account, percent) in used {
            crate::usage::record(&dir, account, Some(serde_json::json!({"used_percentage": percent, "resets_at": later})), None);
        }
        dir
    }

    #[test]
    fn automatic_moves_on_from_an_account_at_its_switch_threshold_95_by_default() {
        let c = db::open(":memory:").unwrap();
        save_names(&c, &["a".into(), "b".into()]).unwrap();
        assert_eq!(pick(&c, Some(AUTO), &usage_at("below", &[(MAIN, 94.0)])).unwrap(), MAIN);
        assert_eq!(pick(&c, Some(AUTO), &usage_at("above", &[(MAIN, 96.0)])).unwrap(), "a");
        let custom = usage_at("custom", &[(MAIN, 96.0), ("a", 50.0)]);
        set_threshold(&c, MAIN, 98.0).unwrap();
        assert_eq!(pick(&c, Some(AUTO), &custom).unwrap(), MAIN);
        set_threshold(&c, MAIN, 80.0).unwrap();
        set_threshold(&c, "a", 40.0).unwrap();
        assert_eq!(pick(&c, Some(AUTO), &custom).unwrap(), "b");
    }

    #[test]
    fn a_switch_threshold_is_kept_to_1_to_100_and_only_for_a_claude_account() {
        let c = with_deepseek();
        assert_eq!(all_thresholds(&c).unwrap(), HashMap::from([(MAIN.into(), 95.0), ("a".into(), 95.0)]));
        set_threshold(&c, MAIN, 150.0).unwrap();
        set_threshold(&c, "a", 0.0).unwrap();
        assert_eq!(all_thresholds(&c).unwrap(), HashMap::from([(MAIN.into(), 100.0), ("a".into(), 1.0)]));
        set_threshold(&c, "a", 72.5).unwrap();
        assert_eq!(thresholds(&c).unwrap().of("a"), 72.5);
        assert_eq!(set_threshold(&c, "ds", 90.0), Err("There is no Claude account named ds.".into()));
        assert_eq!(set_threshold(&c, "nobody", 90.0), Err("There is no Claude account named nobody.".into()));
        assert_eq!(set_threshold(&c, "a", f64::NAN), Err("Give the switch threshold as a percent from 1 to 100.".into()));
        assert_eq!(thresholds(&c).unwrap().of("a"), 72.5);
    }

    #[test]
    fn removing_an_account_forgets_its_switch_threshold() {
        let c = with_deepseek();
        set_threshold(&c, "a", 80.0).unwrap();
        fake_security(0);
        remove(&c, "a").unwrap();
        assert_eq!(thresholds(&c).unwrap(), Thresholds::default());
    }

    /// A database with saved accounts `a` (Claude, saved before kinds were) and `ds` (DeepSeek).
    fn with_deepseek() -> Connection {
        let c = db::open(":memory:").unwrap();
        save_names(&c, &["a".into(), "ds".into()]).unwrap();
        set_kind(&c, "ds", Some(Kind::DeepSeek)).unwrap();
        c
    }

    #[test]
    fn automatics_order_holds_every_unpaused_account_deepseek_included_in_settings_order() {
        let c = with_deepseek();
        assert_eq!(order(&c).unwrap(), [MAIN, "a", "ds"]);
        assert_eq!(claude_order(&c).unwrap(), [MAIN, "a"]);
        set_paused(&c, "ds", true).unwrap();
        assert_eq!(order(&c).unwrap(), [MAIN, "a"]);
        set_paused(&c, "ds", false).unwrap();
        set_paused(&c, "a", true).unwrap();
        assert_eq!(order(&c).unwrap(), [MAIN, "ds"]);
    }

    #[test]
    fn automatic_moves_on_to_a_deepseek_account_which_never_reaches_a_threshold() {
        let c = with_deepseek();
        let usage = usage_at("deepseek", &[(MAIN, 96.0), ("a", 99.0)]);
        assert_eq!(pick(&c, Some(AUTO), &usage).unwrap(), "ds");
        assert_eq!(pick(&c, Some(AUTO), &usage_at("deepseek-free", &[])).unwrap(), MAIN);
        // Chosen for a project by name, it is the one the project runs on.
        assert_eq!(pick(&c, Some("ds"), &usage).unwrap(), "ds");
        set_paused(&c, "ds", true).unwrap();
        assert_ne!(pick(&c, Some(AUTO), &usage).unwrap(), "ds");
    }

    #[test]
    fn saved_accounts_carry_their_kind_and_a_name_without_one_is_claude() {
        let c = with_deepseek();
        assert_eq!(saved(&c).unwrap(), [Saved { name: "a".into(), kind: Kind::Claude }, Saved { name: "ds".into(), kind: Kind::DeepSeek }]);
        assert_eq!(kind(&c, MAIN).unwrap(), Kind::Claude);
        assert_eq!(kind(&c, "a").unwrap(), Kind::Claude);
        assert_eq!(kind(&c, "ds").unwrap(), Kind::DeepSeek);
        // Only DeepSeek accounts are written down; forgetting one makes the name Claude again.
        assert_eq!(db::get_setting(&c, KINDS).unwrap().as_deref(), Some(r#"{"ds":"deepseek"}"#));
        set_kind(&c, "ds", None).unwrap();
        assert_eq!(kind(&c, "ds").unwrap(), Kind::Claude);
        assert_eq!(db::get_setting(&c, KINDS).unwrap().as_deref(), Some("{}"));
        db::set_setting(&c, KINDS, "not json").unwrap();
        assert!(kinds(&c).is_err());
    }

    #[test]
    fn a_cloud_session_takes_the_main_login_for_a_deepseek_choice() {
        let c = with_deepseek();
        let usage = std::env::temp_dir().join(format!("harness-accounts-{}", std::process::id()));
        assert_eq!(pick_claude(&c, Some("ds"), &usage).unwrap(), MAIN);
        assert_eq!(pick_claude(&c, Some("a"), &usage).unwrap(), "a");
        assert_eq!(pick_claude(&c, None, &usage).unwrap(), MAIN);
        assert_eq!(pick_claude(&c, Some(AUTO), &usage).unwrap(), MAIN);
    }

    const DEEPSEEK_UNSET: [&str; 8] = [
        "ANTHROPIC_BASE_URL",
        "ANTHROPIC_AUTH_TOKEN",
        "ANTHROPIC_DEFAULT_FABLE_MODEL",
        "ANTHROPIC_DEFAULT_OPUS_MODEL",
        "ANTHROPIC_DEFAULT_SONNET_MODEL",
        "ANTHROPIC_DEFAULT_HAIKU_MODEL",
        "CLAUDE_CODE_SUBAGENT_MODEL",
        "HARNESS_ACCOUNT_KIND",
    ];

    #[test]
    fn the_main_login_unsets_the_claude_token_and_every_deepseek_variable() {
        let want: Env = std::iter::once(("CLAUDE_CODE_OAUTH_TOKEN", None)).chain(DEEPSEEK_UNSET.map(|v| (v, None))).collect();
        assert_eq!(Login::main(), Login { account: MAIN.into(), kind: Kind::Claude, env: want });
    }

    #[test]
    fn a_claude_account_sets_its_token_and_unsets_every_deepseek_variable() {
        let want: Env = std::iter::once(("CLAUDE_CODE_OAUTH_TOKEN", Some("tok".to_string()))).chain(DEEPSEEK_UNSET.map(|v| (v, None))).collect();
        assert_eq!(Login::new("a", Kind::Claude, Some("tok")).env, want);
    }

    #[test]
    fn a_deepseek_account_points_claude_code_at_deepseek_with_its_key_and_models() {
        let some = |v: &str| Some(v.to_string());
        let want: Env = vec![
            ("ANTHROPIC_BASE_URL", some("https://api.deepseek.com/anthropic")),
            ("ANTHROPIC_AUTH_TOKEN", some("key")),
            ("ANTHROPIC_DEFAULT_FABLE_MODEL", some("deepseek-v4-pro")),
            ("ANTHROPIC_DEFAULT_OPUS_MODEL", some("deepseek-v4-pro")),
            ("ANTHROPIC_DEFAULT_SONNET_MODEL", some("deepseek-flash")),
            ("ANTHROPIC_DEFAULT_HAIKU_MODEL", some("deepseek-flash")),
            ("CLAUDE_CODE_SUBAGENT_MODEL", some("deepseek-flash")),
            ("HARNESS_ACCOUNT_KIND", some("deepseek")),
            ("CLAUDE_CODE_OAUTH_TOKEN", None),
            ("ANTHROPIC_API_KEY", None),
            ("ANTHROPIC_MODEL", None),
        ];
        assert_eq!(Login::new("ds", Kind::DeepSeek, Some("key")).env, want);
    }

    #[test]
    fn apply_sets_and_removes_the_logins_variables_on_a_command() {
        let mut cmd = Command::new("true");
        Login::new("a", Kind::Claude, Some("tok")).apply(&mut cmd);
        let envs: HashMap<_, _> = cmd.get_envs().map(|(k, v)| (k.to_string_lossy().into_owned(), v.map(|v| v.to_string_lossy().into_owned()))).collect();
        assert_eq!(envs["CLAUDE_CODE_OAUTH_TOKEN"].as_deref(), Some("tok"));
        assert_eq!(envs["ANTHROPIC_BASE_URL"], None);
        assert_eq!(envs.len(), 9);
    }

    #[test]
    fn the_main_login_is_read_from_no_keychain() {
        let db = std::sync::Mutex::new(db::open(":memory:").unwrap());
        assert_eq!(login(&db, MAIN).unwrap(), Login::main());
    }

    #[test]
    fn a_missing_secret_names_the_accounts_provider() {
        let db = std::sync::Mutex::new(with_deepseek());
        let name = "gone".to_string();
        save_names(&db.lock().unwrap(), std::slice::from_ref(&name)).unwrap();
        // 44: `security` found no such item.
        fake_security(44);
        let err = login(&db, &name).unwrap_err();
        assert!(err.starts_with(&format!("The token of the Claude account {name} is not in the Keychain")), "{err}");
        set_kind(&db.lock().unwrap(), &name, Some(Kind::DeepSeek)).unwrap();
        let err = login(&db, &name).unwrap_err();
        assert!(err.starts_with(&format!("The API key of the DeepSeek account {name} is not in the Keychain")), "{err}");
    }

    #[test]
    fn a_claude_token_and_a_deepseek_key_each_get_their_own_check() {
        let token = "sk-ant-oat01-abc~+/=.0123456789";
        assert_eq!(validate_secret(Kind::Claude, &format!("  {token}\n")), Ok(token));
        assert_eq!(validate_secret(Kind::Claude, " "), Err("Paste the token.".into()));
        let not_token = "That does not look like a Claude token. Copy the whole token `claude setup-token` prints, and nothing else.";
        assert_eq!(validate_secret(Kind::Claude, "short"), Err(not_token.into()));
        assert_eq!(validate_secret(Kind::Claude, &"a".repeat(501)), Err(not_token.into()));
        assert_eq!(validate_secret(Kind::Claude, &"a".repeat(500)).map(str::len), Ok(500));
        let key = fake_key();
        assert_eq!(validate_secret(Kind::DeepSeek, &key), Ok(key.as_str()));
        assert_eq!(validate_secret(Kind::DeepSeek, ""), Err("Paste the API key.".into()));
        let not_key = "That does not look like a DeepSeek API key. Copy the whole API key DeepSeek's platform shows when you create it, and nothing else.";
        // A Claude token's other characters are not in a DeepSeek key, and its length limit is lower.
        assert_eq!(validate_secret(Kind::DeepSeek, token), Err(not_key.into()));
        assert_eq!(validate_secret(Kind::DeepSeek, &"a".repeat(201)), Err(not_key.into()));
        assert_eq!(validate_secret(Kind::DeepSeek, "sk-short"), Err(not_key.into()));
    }

    #[test]
    fn add_checks_the_name_and_secret_before_the_keychain() {
        let c = db::open(":memory:").unwrap();
        assert_eq!(add(&c, "ds", Kind::DeepSeek, "not a key"), Err("That does not look like a DeepSeek API key. Copy the whole API key DeepSeek's platform shows when you create it, and nothing else.".into()));
        save_names(&c, &["DS".into()]).unwrap();
        assert_eq!(add(&c, "ds", Kind::DeepSeek, &fake_key()), Err("There is already an account named ds.".into()));
        assert_eq!(saved(&c).unwrap(), [Saved { name: "DS".into(), kind: Kind::Claude }]);
    }
}
