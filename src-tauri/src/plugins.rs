//! Which Claude Code plugins the agents Harness starts may load. A plugin can run code when any session starts (its
//! hooks), and every session on the Mac loads every plugin the user turned on, so one slow plugin slows every agent.
//! Harness starts each agent with the user's own plugins turned off (`settings_for`), except those the user lets
//! through for that agent's persona in Settings. Plugins the organization turns on (managed settings) cannot be turned
//! off by any session, and plugins a repository turns on are left as the repository says. A plugin the user installs
//! later is noticed when an agent next starts: it stays off until the user answers whether every agent may load it.
//! Every agent also loads Harness's own plugin, `harness` (the repository's skills/ folder, bundled with the app), and
//! a skill of the user's with the name of one of its skills is turned off, so agents run Harness's copy (`dir`).
//! No Tauri.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use rusqlite::Connection;
use serde_json::{json, Value};

use crate::db;

/// The settings key of `Access`, as JSON.
const KEY: &str = "plugin_access";

/// Where macOS keeps the organization's managed settings for Claude Code.
const MANAGED: &str = "/Library/Application Support/ClaudeCode";

/// The skills of the `harness` plugin, which a session lists as `harness:<name>`. A personal skill of the same name,
/// as the copy of `deklonk` Harness once wrote to ~/.claude/skills, is turned off (`settings_for`).
pub const SKILLS: &[&str] = &["deklonk"];

/// The `harness` plugin's folder for `claude --plugin-dir`: `skills` in the app's resources folder `resources`, or the
/// repository's skills/ folder when the app has none bundled there, as when it runs from a build of the repository.
pub fn dir(resources: Option<&Path>) -> PathBuf {
    let bundled = resources
        .map(|r| r.join("skills"))
        .filter(|d| d.join(".claude-plugin").join("plugin.json").is_file());
    bundled.unwrap_or_else(|| {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("skills")
    })
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Access {
    /// The user's plugins Harness has seen, answered for or there when Harness first looked.
    pub known: Vec<String>,
    /// Plugins an agent's start found that the user has not answered for yet; off until they do.
    pub pending: Vec<String>,
    /// By persona name, the user's plugins its agents may load.
    pub allowed: BTreeMap<String, Vec<String>>,
}

/// What the Personas tab shows: the organization's plugins (always on), the user's, and which persona may load which.
#[derive(serde::Serialize)]
pub struct View {
    pub org: Vec<String>,
    pub yours: Vec<String>,
    pub allowed: BTreeMap<String, Vec<String>>,
}

fn read_json(path: &Path) -> Value {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or(Value::Null)
}

/// Claude Code's list of installed plugins: each plugin's id (`name@marketplace`) with the scope it was installed for.
fn installed(home: &Path) -> Vec<(String, String)> {
    let v = read_json(
        &home
            .join(".claude")
            .join("plugins")
            .join("installed_plugins.json"),
    );
    let Some(plugins) = v["plugins"].as_object() else {
        return Vec::new();
    };
    plugins
        .iter()
        .flat_map(|(id, list)| {
            list.as_array().into_iter().flatten().map(move |e| {
                (
                    id.clone(),
                    e["scope"].as_str().unwrap_or("user").to_string(),
                )
            })
        })
        .collect()
}

/// The plugins the organization turns on: `enabledPlugins` in the managed settings file, its drop-in folder and the
/// settings Claude Code fetches for the account, and those installed for the organization.
pub fn org(home: &Path) -> BTreeSet<String> {
    let dir = Path::new(MANAGED);
    let mut files = vec![
        dir.join("managed-settings.json"),
        home.join(".claude").join("remote-settings.json"),
    ];
    if let Ok(entries) = std::fs::read_dir(dir.join("managed-settings.d")) {
        files.extend(
            entries
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|e| e == "json")),
        );
    }
    let mut on = BTreeSet::new();
    for f in &files {
        if let Some(m) = read_json(f)["enabledPlugins"].as_object() {
            on.extend(
                m.iter()
                    .filter(|(_, v)| **v == Value::Bool(true))
                    .map(|(k, _)| k.clone()),
            );
        }
    }
    on.extend(
        installed(home)
            .into_iter()
            .filter(|(_, scope)| scope == "managed")
            .map(|(id, _)| id),
    );
    on
}

/// The user's own plugins: installed for the user, and not turned on by the organization. Sorted.
pub fn yours(home: &Path) -> Vec<String> {
    let org = org(home);
    let ids: BTreeSet<String> = installed(home)
        .into_iter()
        .filter(|(id, scope)| scope == "user" && !org.contains(id))
        .map(|(id, _)| id)
        .collect();
    ids.into_iter().collect()
}

fn save(c: &Connection, a: &Access) -> Result<(), String> {
    db::set_setting(
        c,
        KEY,
        &serde_json::to_string(a).map_err(|e| e.to_string())?,
    )
}

/// The stored access. The first time, every plugin installed then is known and off, with nothing to ask.
pub fn load(c: &Connection, home: &Path) -> Result<Access, String> {
    if let Some(j) = db::get_setting(c, KEY)? {
        return serde_json::from_str(&j).map_err(|e| e.to_string());
    }
    let a = Access {
        known: yours(home),
        ..Access::default()
    };
    save(c, &a)?;
    Ok(a)
}

pub fn view(c: &Connection, home: &Path) -> Result<View, String> {
    Ok(View {
        org: org(home).into_iter().collect(),
        yours: yours(home),
        allowed: load(c, home)?.allowed,
    })
}

/// Saves which persona may load which plugin, from Settings.
pub fn set_allowed(
    c: &Connection,
    home: &Path,
    allowed: BTreeMap<String, Vec<String>>,
) -> Result<(), String> {
    let mut a = load(c, home)?;
    a.allowed = allowed
        .into_iter()
        .filter(|(_, ids)| !ids.is_empty())
        .collect();
    save(c, &a)
}

/// The settings an agent running as `persona` starts with (`claude --settings`): `enabledPlugins` turning off each of
/// the user's plugins the persona may not load, the rest staying as the user's own settings have them; and
/// `skillOverrides` turning off the user's own skills named as the `harness` plugin's (SKILLS). A plugin seen here for
/// the first time goes into `pending`, for the user to answer for. `persona` empty: every plugin of the user's off.
pub fn settings_for(c: &Connection, home: &Path, persona: &str) -> Result<Value, String> {
    let mut a = load(c, home)?;
    let yours = yours(home);
    let new: Vec<String> = yours
        .iter()
        .filter(|id| !a.known.contains(id) && !a.pending.contains(id))
        .cloned()
        .collect();
    if !new.is_empty() {
        a.pending.extend(new);
        save(c, &a)?;
    }
    let allowed = a
        .allowed
        .get(persona)
        .map(Vec::as_slice)
        .unwrap_or_default();
    let off: serde_json::Map<String, Value> = yours
        .into_iter()
        .filter(|id| !allowed.contains(id))
        .map(|id| (id, Value::Bool(false)))
        .collect();
    let skills: serde_json::Map<String, Value> = SKILLS
        .iter()
        .map(|s| (s.to_string(), json!("off")))
        .collect();
    Ok(json!({ "enabledPlugins": off, "skillOverrides": skills }))
}

/// The plugins waiting for the user's answer that are still installed.
pub fn pending(c: &Connection, home: &Path) -> Result<Vec<String>, String> {
    let yours = yours(home);
    Ok(load(c, home)?
        .pending
        .into_iter()
        .filter(|id| yours.contains(id))
        .collect())
}

/// The user's answer for plugin `id`: with `allow`, every persona in `personas` may load it from now on; without, it
/// stays off. Either way it is no longer asked about.
pub fn decide(
    c: &Connection,
    home: &Path,
    id: &str,
    allow: bool,
    personas: &[String],
) -> Result<(), String> {
    let mut a = load(c, home)?;
    a.pending.retain(|p| p != id);
    if !a.known.iter().any(|k| k == id) {
        a.known.push(id.to_string());
    }
    if allow {
        for p in personas {
            let list = a.allowed.entry(p.clone()).or_default();
            if !list.iter().any(|k| k == id) {
                list.push(id.to_string());
            }
        }
    }
    save(c, &a)
}

#[cfg(test)]
mod tests;
