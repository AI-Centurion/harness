//! The texts an agent starts with, saved as it starts, so its Raw prompt tab counts and labels them as they were then,
//! not as the files are after a later edit.

use super::*;

/// One file or piece of text an agent starts with: its name, as the Raw prompt tab shows it, and its text.
#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, PartialEq)]
pub struct SourceText {
    pub name: String,
    pub text: String,
}

/// What an agent started with, and whether it was saved as it started: false when rebuilt from the files as they
/// are now, for an agent started before Harness saved them.
pub struct AgentSources {
    pub texts: Vec<SourceText>,
    pub saved: bool,
}

fn sources_path(data: &Path, id: i64) -> PathBuf {
    data.join(format!("prompt-sources-{id}.json"))
}

/// What an agent's rules file holds, part by part: `commands`, the help of `harness-command`, the rules from Settings, the project's instructions, the
/// Production rules when it is set to production quality, then the agent's own `sections`, together as `own_name`.
pub(super) fn rules_parts(app: &AppHandle, project: &db::Project, commands: String, own_name: &str, sections: &[String]) -> Result<Vec<SourceText>, String> {
    let settings_rules = with_db(&app.state::<Db>(), crate::commands::settings::read_settings)?.rules;
    let production = if project.production { tmux::PRODUCTION_RULES.to_string() } else { String::new() };
    let own = joined(sections.iter().map(String::as_str));
    Ok(source_texts([
        ("Harness commands", commands),
        ("Rules from Settings", settings_rules),
        ("Project instructions", crate::commands::terminals::project_instructions(app, project)?),
        ("Production rules", production),
        (own_name, own),
    ]))
}

/// Each name and text of `parts`, in order.
pub(super) fn source_texts<const N: usize>(parts: [(&str, String); N]) -> Vec<SourceText> {
    parts.into_iter().map(|(name, text)| SourceText { name: name.into(), text }).collect()
}

/// An agent's rules file: its `parts` (`rules_parts`) in order.
pub(super) fn rules_text(parts: &[SourceText]) -> String {
    format!("{}\n", joined(parts.iter().map(|p| p.text.as_str())))
}

/// `texts`, each trimmed and the empty ones left out, with a blank line between two.
fn joined<'a>(texts: impl Iterator<Item = &'a str>) -> String {
    texts.map(str::trim).filter(|t| !t.is_empty()).collect::<Vec<_>>().join("\n\n")
}

/// Item `id`'s agent as it starts: what it is started with in `folder`, where `claude` runs.
pub(super) struct AgentStart<'a> {
    pub(super) id: i64,
    /// Its rules file's parts (`rules_parts`).
    pub(super) rules: Vec<SourceText>,
    /// The persona it runs as (`--agent`).
    pub(super) persona: Option<&'a str>,
    pub(super) folder: &'a str,
    /// Whether it runs on a GitHub runner, which reads only the instruction files inside the repository.
    pub(super) on_github: bool,
    pub(super) first_message: &'a str,
}

/// Saves what an agent starts with, for its Raw prompt tab: its rules, its persona's prompt, the instruction files
/// Claude Code reads where it runs, and its first message.
pub(super) fn save_sources(app: &AppHandle, start: AgentStart) -> Result<(), String> {
    let data = data_dir(app)?;
    let home = home(app)?;
    let mut texts = start.rules;
    texts.extend(persona_source(&data, start.persona));
    let files = file_sources(&home, &[start.folder.to_string()]);
    let inside = |name: &str| !start.on_github || !(name.starts_with("~/") || name.starts_with('/'));
    texts.extend(files.into_iter().filter(|(name, _)| inside(name)).map(|(name, text)| SourceText { name, text }));
    texts.push(SourceText { name: FIRST_MESSAGE.into(), text: start.first_message.to_string() });
    let json = serde_json::to_vec(&texts).map_err(|e| e.to_string())?;
    std::fs::write(sources_path(&data, start.id), json).map_err(|e| format!("Could not save what the agent starts with: {e}"))
}

/// The name of an agent's first message among its sources.
const FIRST_MESSAGE: &str = "First message";

/// The prompt of persona `persona` in the agents file Claude Code is given, under its name.
pub(super) fn persona_source(data: &Path, persona: Option<&str>) -> Option<SourceText> {
    let persona = persona.filter(|p| !p.is_empty())?;
    let agents = std::fs::read_to_string(data.join(crate::commands::settings::AGENTS_FILE)).ok()?;
    let text = serde_json::from_str::<serde_json::Value>(&agents).ok()?[persona]["prompt"].as_str()?.to_string();
    Some(SourceText { name: format!("Persona: {persona}"), text })
}

/// What `item`'s agent started with: as saved when it started, else rebuilt from its rules file, its persona, the
/// instruction files in the project's folder and its session's first message as they are now.
pub(super) fn agent_sources(app: &AppHandle, item: &QueueItem) -> Result<AgentSources, String> {
    let data = data_dir(app)?;
    if let Some(texts) = std::fs::read(sources_path(&data, item.id)).ok().and_then(|b| serde_json::from_slice(&b).ok()) {
        return Ok(AgentSources { texts, saved: true });
    }
    let projects = with_db(&app.state::<Db>(), |c| db::list_projects(c, true))?;
    let project = projects.iter().find(|p| p.id == item.project_id).ok_or("This project no longer exists.")?;
    let folder = main_folder(app, project)?;
    let home = home(app)?;
    let read = |p: &Path| std::fs::read_to_string(p).ok();
    let mut texts: Vec<SourceText> = read(&data.join(format!("worker-rules-{}.md", item.id))).map(|text| SourceText { name: "Rules file".into(), text }).into_iter().collect();
    texts.extend(persona_source(&data, item_persona(item)));
    texts.extend(file_sources(&home, std::slice::from_ref(&folder)).into_iter().map(|(name, text)| SourceText { name, text }));
    let transcript = item.worker_session_id.as_ref().map(|s| sessions::records_dir(&home.join(".claude"), &folder).join(format!("{s}.jsonl")));
    if let Some(text) = transcript.and_then(|t| read(&t)).and_then(|t| first_message(&t)) {
        texts.push(SourceText { name: FIRST_MESSAGE.into(), text });
    }
    Ok(AgentSources { texts, saved: false })
}

/// The persona `item`'s agent runs as: a conversation's (`conversation_persona`), else the item's own.
pub(super) fn item_persona(item: &QueueItem) -> Option<&str> {
    if item.kind.as_deref() == Some("conversation") { Some(conversation_persona(item.persona.as_deref())) } else { item.persona.as_deref() }
}
