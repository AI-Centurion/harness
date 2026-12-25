//! The size of what a new queue worker of a project is started with, for the project bar's donut: names, bytes and
//! line counts only, never the text.

use super::*;

/// One file or piece of text a new worker starts with.
#[derive(serde::Serialize, Debug, PartialEq)]
pub struct PromptSource {
    /// The file's path, or what the text is, such as "Production rules".
    pub name: String,
    pub bytes: usize,
    pub lines: usize,
}

/// The persona counted as a new worker's: the default coder. The triager may pick another for an item.
const WORKER_PERSONA: &str = "coder";

/// The agent name the worker's sections are counted with: each worker's name differs, by a few bytes.
const SAMPLE_AGENT_NAME: &str = "agent-name";

/// What a new queue worker of project `project_id` starts with, largest first: the text Harness adds and the
/// instruction files Claude Code reads in each of the project's folders, each counted once.
pub fn prompt_size(app: &AppHandle, project_id: &str) -> Result<Vec<PromptSource>, String> {
    let db = app.state::<Db>();
    let projects = with_db(&db, |c| db::list_projects(c, true))?;
    let project = projects.iter().find(|p| p.id == project_id).ok_or("This project no longer exists.")?;
    let settings_rules = with_db(&db, crate::commands::settings::read_settings)?.rules;
    let persona = with_db(&db, personas::load)?.personas.into_iter().find(|p| p.name == WORKER_PERSONA).map(|p| p.body).unwrap_or_default();
    let texts = [
        ("Rules from Settings".to_string(), settings_rules),
        ("Project instructions".to_string(), crate::commands::terminals::project_instructions(app, project)?),
        ("Production rules".to_string(), if project.production { tmux::PRODUCTION_RULES.to_string() } else { String::new() }),
        (format!("Worker persona: {WORKER_PERSONA}"), persona),
        ("Worker instructions".to_string(), worker_sections(SAMPLE_AGENT_NAME, None).iter().map(|s| s.trim()).filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n\n")),
    ];
    let mut folders: Vec<String> = project.project_contexts.iter().map(|f| f.path.clone()).collect();
    if folders.is_empty() {
        folders.push(main_folder(app, project)?);
    }
    Ok(sources(&texts, &file_sources(&home(app)?, &folders)))
}

/// `texts` and `files` as one list without the empty ones, largest first. Each text is counted trimmed, as a worker's
/// rules file holds it.
pub(super) fn sources(texts: &[(String, String)], files: &[(String, String)]) -> Vec<PromptSource> {
    let texts = texts.iter().map(|(name, text)| (name, text.trim()));
    let files = files.iter().map(|(name, text)| (name, text.as_str()));
    let mut out: Vec<PromptSource> = texts
        .chain(files)
        .filter(|(_, text)| !text.trim().is_empty())
        .map(|(name, text)| PromptSource { name: name.clone(), bytes: text.len(), lines: text.lines().count() })
        .collect();
    out.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.name.cmp(&b.name)));
    out
}

/// The name and text of each instruction file Claude Code reads in any of `folders`, a file reached from two of them
/// once.
pub(super) fn file_sources(home: &Path, folders: &[String]) -> Vec<(String, String)> {
    let mut seen = HashSet::new();
    let files = folders.iter().flat_map(|f| instruction_files(home, f)).filter(|p| seen.insert(p.clone()));
    files.filter_map(|p| Some((file_name(home, folders, &p), std::fs::read_to_string(&p).ok()?))).collect()
}

/// How the list names `path`: by the name of the project folder it is in, so two repositories' CLAUDE.md files tell
/// apart, else from the home folder as `~`, else in full.
fn file_name(home: &Path, folders: &[String], path: &Path) -> String {
    let in_folder = folders.iter().map(Path::new).find_map(|f| Some((f.file_name()?, path.strip_prefix(f).ok()?)));
    match (in_folder, path.strip_prefix(home)) {
        (Some((folder, rest)), _) => Path::new(folder).join(rest).to_string_lossy().into_owned(),
        (None, Ok(rest)) => format!("~/{}", rest.to_string_lossy()),
        (None, Err(_)) => path.to_string_lossy().into_owned(),
    }
}
