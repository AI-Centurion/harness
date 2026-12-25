//! Adding and removing accounts, with their secrets checked before the Keychain.

use super::*;

/// Trims `name` and checks it is 1 to 32 letters, digits, `-`, `_` or `.`, so it needs no quoting in the
/// `security` command it is written into.
pub(super) fn validate_name(name: &str) -> Result<&str, String> {
    let name = name.trim();
    if name.is_empty() || name.len() > 32 || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b)) {
        return Err("Give the account a name of 1 to 32 letters, digits, \"-\", \"_\" or \".\", with no spaces.".into());
    }
    Ok(name)
}

/// Trims `secret` and checks it looks like one of `kind`'s: a Claude token is 20 to 500 of the characters tokens are
/// made of, a DeepSeek API key 20 to 200 letters, digits, `-` or `_`. The error never contains the secret.
pub(super) fn validate_secret(kind: Kind, secret: &str) -> Result<&str, String> {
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
    save_item(kind.service(), name, kind.secret_name(), token)?;
    set_kind(c, name, Some(kind))?;
    list.push(name.to_string());
    save_names(c, &list)
}

/// Deletes the token from the Keychain and the name from the list. Refused while a project or the app's choice for
/// GitHub runners uses the account.
pub fn remove(c: &Connection, name: &str) -> Result<(), String> {
    refuse_if_in_use(c, name)?;
    delete_secret(name, kind(c, name)?)?;
    if paused(c)?.iter().any(|n| n == name) {
        set_paused(c, name, false)?;
    }
    save_threshold(c, name, None)?;
    clear_selection(c, name)?;
    set_kind(c, name, None)?;
    let list: Vec<String> = names(c)?.into_iter().filter(|n| n != name).collect();
    save_names(c, &list)
}

/// An error naming the projects, archived ones included, that run on account `name`, on this Mac or on GitHub
/// runners, or saying that the app's choice for GitHub runners is it; Ok when none is.
pub(super) fn refuse_if_in_use(c: &Connection, name: &str) -> Result<(), String> {
    if github_runner_account(c)? == name {
        return Err("GitHub runners use this account. Choose another in Settings → Remote work first.".into());
    }
    let mut users = Vec::new();
    for project in db::list_projects(c, true)? {
        if project.account.as_deref() == Some(name) || project_github_runner_account(c, &project.id)? == name {
            users.push(project.name);
        }
    }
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
