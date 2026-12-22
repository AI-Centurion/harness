//! Personas: every kind of agent Harness starts. Most are the agent types queue workers and conversations run as
//! (queue.rs): each a Claude Code agent definition (name, description, model, a short tool list, and instructions that
//! replace the default system prompt), so an agent starts with a much smaller context than one with every tool. The
//! rest have a `role` (ROLES): Harness's own agents, the triager, the context mapper, the judge, the Slack triager, the
//! Slack voice writer and the issue reporter, whose instructions and model the user can change, but whose name and tools
//! Harness fixes, since their answers must keep the shape Harness reads. The defaults are the files in
//! `prompts/personas/` in this repository, copied into the settings table at first start; the table holds the user's
//! edits. The JSON for `claude --agents` is written to the
//! data folder, where each worker's command reads it. No Tauri.

use std::collections::BTreeMap;

use rusqlite::Connection;

use crate::db;

/// The settings key of the user's personas, with what each default came from (`Store`, as JSON).
const KEY: &str = "persona_store";

const DEFAULTS: &[&str] = &[
    include_str!("../../prompts/personas/coder.md"),
    include_str!("../../prompts/personas/simple-coder.md"),
    include_str!("../../prompts/personas/chat.md"),
    include_str!("../../prompts/personas/triager.md"),
    include_str!("../../prompts/personas/context-mapper.md"),
    include_str!("../../prompts/personas/judge.md"),
    include_str!("../../prompts/personas/slack-triager.md"),
    include_str!("../../prompts/personas/slack-voice.md"),
    include_str!("../../prompts/personas/issue-reporter.md"),
];

/// The roles of Harness's own agents, each the `role` of one shipped default.
pub const TRIAGER: &str = "triager";
pub const MAPPER: &str = "context-mapper";
pub const JUDGE: &str = "judge";
pub const SLACK_TRIAGER: &str = "slack-triager";
pub const SLACK_VOICE: &str = "slack-voice";
pub const ISSUE_REPORTER: &str = "issue-reporter";
pub const ROLES: &[&str] = &[
    TRIAGER,
    MAPPER,
    JUDGE,
    SLACK_TRIAGER,
    SLACK_VOICE,
    ISSUE_REPORTER,
];

/// Defaults no longer shipped: the conversation personas that `chat` replaced.
const RETIRED: &[&str] = &["researcher", "actor"];

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
pub struct Persona {
    pub name: String,
    pub description: String,
    /// One of `tmux::MODELS`, or empty for the model of the session that starts it.
    pub model: String,
    /// Comma-separated tool names; empty for every tool.
    pub tools: String,
    pub body: String,
    /// One of ROLES for Harness's own agents, empty for an agent type workers and conversations run as.
    #[serde(default)]
    pub role: String,
}

impl Persona {
    /// The tools as `claude --tools` takes them: names separated by commas, without spaces.
    pub fn tool_flag(&self) -> String {
        self.tools
            .split(',')
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .collect::<Vec<_>>()
            .join(",")
    }
}

/// What the database holds. A default's base is the shipped text the user's copy was last brought up to date with;
/// a default with a base but no persona of its name was deleted by the user and stays deleted. A store saved while
/// projects had request buttons also holds `buttons` and `button_bases`, and each persona its `buttons`, and one saved
/// by older versions holds `guide`, `guide_base` and `newer_guide`: unread.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Store {
    pub personas: Vec<Persona>,
    pub bases: BTreeMap<String, Persona>,
    /// Shipped defaults newer than their base, for personas the user changed: shown in Settings until they choose.
    pub newer: BTreeMap<String, Persona>,
}

/// Reads a persona file: `key: value` frontmatter lines between `---` lines, then the body. A value in double quotes
/// is read as a JSON string.
pub fn parse(text: &str) -> Option<Persona> {
    let (head, body) = text.strip_prefix("---\n")?.split_once("\n---\n")?;
    let mut p = Persona {
        name: String::new(),
        description: String::new(),
        model: String::new(),
        tools: String::new(),
        body: body.trim().to_string(),
        role: String::new(),
    };
    for line in head.lines() {
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        let value = value.trim();
        let value = if value.starts_with('"') {
            serde_json::from_str(value).ok()?
        } else {
            value.to_string()
        };
        match key.trim() {
            "name" => p.name = value,
            "description" => p.description = value,
            "model" => p.model = value,
            "tools" => p.tools = value,
            "role" => p.role = value,
            _ => {}
        }
    }
    (!p.name.is_empty()).then_some(p)
}

pub fn defaults() -> Vec<Persona> {
    DEFAULTS.iter().filter_map(|t| parse(t)).collect()
}

/// Brings `stored` up to date with the shipped defaults; None (nothing stored yet) gives the defaults. A default whose
/// shipped text changed replaces the user's copy while that copy still equals its base, and otherwise waits in
/// `newer` for the user to choose. A deleted default stays deleted; a default new in this version is added. A retired
/// default goes while the user's copy still equals its base; a changed copy stays as one of the user's own. The persona
/// of an agent Harness no longer has goes either way, as `validate` refuses its role.
pub fn reconcile(shipped: &[Persona], stored: Option<Store>) -> Store {
    let Some(mut s) = stored else {
        return Store {
            personas: shipped.to_vec(),
            bases: shipped
                .iter()
                .map(|d| (d.name.clone(), d.clone()))
                .collect(),
            ..Store::default()
        };
    };
    for name in RETIRED {
        if let Some(b) = s.bases.remove(*name) {
            s.personas.retain(|p| *p != b);
        }
        s.newer.remove(*name);
    }
    let known = |p: &Persona| p.role.is_empty() || ROLES.contains(&p.role.as_str());
    s.personas.retain(known);
    s.bases.retain(|_, p| known(p));
    s.newer.retain(|_, p| known(p));
    update(
        shipped,
        |p| &p.name,
        &mut s.personas,
        &mut s.bases,
        &mut s.newer,
    );
    // Harness's own agents cannot go: one missing (from a store saved before it shipped as a persona) comes back.
    for d in shipped.iter().filter(|d| !d.role.is_empty()) {
        if !s.personas.iter().any(|p| p.role == d.role) {
            s.personas.push(d.clone());
            s.bases.insert(d.name.clone(), d.clone());
        }
    }
    s
}

/// Brings the user's `mine` up to date with the `shipped` defaults, each known by `key`; see `reconcile`.
fn update<T: Clone + PartialEq>(
    shipped: &[T],
    key: fn(&T) -> &String,
    mine: &mut Vec<T>,
    bases: &mut BTreeMap<String, T>,
    newer: &mut BTreeMap<String, T>,
) {
    for d in shipped {
        let k = key(d);
        let i = mine.iter().position(|p| key(p) == k);
        match (i, bases.get(k)) {
            (None, Some(_)) => continue, // deleted by the user
            (None, None) => mine.push(d.clone()),
            (Some(i), b) if mine[i] == *d || b == Some(d) => {}
            (Some(i), Some(b)) if mine[i] == *b => mine[i] = d.clone(),
            // Changed by the user, or one of theirs that a new default is named like.
            (Some(_), _) => {
                newer.insert(k.clone(), d.clone());
                continue;
            }
        }
        newer.remove(k);
        bases.insert(k.clone(), d.clone());
    }
}

fn load_store(c: &Connection) -> Result<Option<Store>, String> {
    db::get_setting(c, KEY)?
        .map(|json| serde_json::from_str(&json).map_err(|e| e.to_string()))
        .transpose()
}

fn write_store(c: &Connection, s: &Store) -> Result<(), String> {
    db::set_setting(
        c,
        KEY,
        &serde_json::to_string(s).map_err(|e| e.to_string())?,
    )
}

/// Run at each app start: seeds the database on the first, and brings it up to date with this version's defaults.
pub fn sync(c: &Connection) -> Result<Store, String> {
    let stored = load_store(c)?;
    let s = reconcile(&defaults(), stored.clone());
    if stored.as_ref() != Some(&s) {
        write_store(c, &s)?;
    }
    Ok(s)
}

pub fn load(c: &Connection) -> Result<Store, String> {
    Ok(load_store(c)?.unwrap_or_else(|| reconcile(&defaults(), None)))
}

/// The persona of Harness's agent `role` (one of ROLES): the user's copy, else the shipped default.
pub fn role(c: &Connection, role: &str) -> Result<Persona, String> {
    let mine = load(c)?.personas.into_iter().find(|p| p.role == role);
    mine.or_else(|| defaults().into_iter().find(|p| p.role == role))
        .ok_or_else(|| format!("No persona has the role {role}."))
}

/// Saves the user's personas. `pending` names the newer defaults the user has not chosen for yet; for each newer
/// default no longer pending, the choice was made (the user's copy or the new default is in `personas`), so it
/// becomes the base.
pub fn save(c: &Connection, personas: Vec<Persona>, pending: &[String]) -> Result<(), String> {
    let mut s = load(c)?;
    let chosen: Vec<String> = s
        .newer
        .keys()
        .filter(|n| !pending.contains(n))
        .cloned()
        .collect();
    for name in chosen {
        if let Some(d) = s.newer.remove(&name) {
            s.bases.insert(name, d);
        }
    }
    s.personas = personas;
    write_store(c, &s)
}

/// The JSON for Claude Code's `--agents`: each persona's description, instructions, and its model and tools when set.
/// Harness's own agents are left out, but for the issue reporter, the one a conversation runs as.
pub fn agents_json(personas: &[Persona]) -> String {
    let all: serde_json::Map<String, serde_json::Value> = personas
        .iter()
        .filter(|p| p.role.is_empty() || p.role == ISSUE_REPORTER)
        .map(|p| {
            let mut a = serde_json::json!({ "description": p.description, "prompt": p.body });
            if !p.model.is_empty() {
                a["model"] = p.model.clone().into();
            }
            let mut tools: Vec<String> = p
                .tools
                .split(',')
                .map(str::trim)
                .filter(|t| !t.is_empty())
                .map(String::from)
                .collect();
            if !tools.is_empty() {
                // A tools list is the agent's whole tool set; question blocks, skills and the Harness tools are always
                // available. Only conversations are started with the Harness tools' server, so workers do not get them.
                let always = ["AskUserQuestion".to_string(), "Skill".to_string()]
                    .into_iter()
                    .chain(crate::tools::names());
                for t in always {
                    if !tools.contains(&t) {
                        tools.push(t);
                    }
                }
                a["tools"] = tools.into();
            }
            (p.name.clone(), a)
        })
        .collect();
    serde_json::Value::Object(all).to_string()
}

/// Checks what the settings dialog sends before it is saved.
pub fn validate(personas: &[Persona], models: &[&str]) -> Result<(), String> {
    for (i, p) in personas.iter().enumerate() {
        let ok_name = !p.name.is_empty()
            && p.name
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
        if !ok_name {
            return Err(format!(
                "The persona name \"{}\" may hold only lower-case letters, digits and hyphens.",
                p.name
            ));
        }
        if personas[..i].iter().any(|q| q.name == p.name) {
            return Err(format!("Two personas are named {}.", p.name));
        }
        if p.description.trim().is_empty() || p.description.contains('\n') {
            return Err(format!(
                "The persona {} needs a description of one line.",
                p.name
            ));
        }
        if !p.model.is_empty() && !models.contains(&p.model.as_str()) {
            return Err(format!(
                "The persona {} has an unknown model, {}.",
                p.name, p.model
            ));
        }
        if p.tools.contains('\n') {
            return Err(format!(
                "The tools of the persona {} must be on one line.",
                p.name
            ));
        }
    }
    // Harness reads its own agents' answers in a fixed shape, so each stays, under its name and with its tools.
    for d in defaults().iter().filter(|d| !d.role.is_empty()) {
        match personas.iter().find(|p| p.role == d.role) {
            None => {
                return Err(format!(
                    "The persona {} is one of Harness's own agents and cannot be deleted.",
                    d.name
                ))
            }
            Some(p) if p.name != d.name || p.tools != d.tools => {
                return Err(format!("The persona {} is one of Harness's own agents: its name and tools cannot change.", d.name));
            }
            Some(_) => {}
        }
    }
    if let Some(p) = personas
        .iter()
        .find(|p| !p.role.is_empty() && !ROLES.contains(&p.role.as_str()))
    {
        return Err(format!(
            "The persona {} has an unknown role, {}.",
            p.name, p.role
        ));
    }
    Ok(())
}

/// The personas a queue item or a conversation can run as: all but Harness's own agents.
pub fn for_work(personas: &[Persona]) -> impl Iterator<Item = &Persona> {
    personas.iter().filter(|p| p.role.is_empty())
}

#[cfg(test)]
mod tests;
