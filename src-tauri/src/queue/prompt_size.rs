//! The size of what a queue worker or conversation started with, for the Raw prompt tab's donut: names, characters
//! and line counts only, never the text. Claude Code's own text is not counted.

use super::*;

/// One file or piece of text an agent starts with.
#[derive(serde::Serialize, Debug, PartialEq)]
pub struct PromptSource {
    /// The file's path, or what the text is, such as "Production rules".
    pub name: String,
    pub characters: usize,
    pub lines: usize,
}

/// What an agent started with, source by source.
#[derive(serde::Serialize, Debug, PartialEq)]
pub struct PromptSize {
    pub sources: Vec<PromptSource>,
    /// Whether the texts were saved as the agent started; false when counted from the files as they are now.
    pub saved: bool,
}

/// What item `id`'s agent started with, largest first (`agent_sources`).
pub fn prompt_size(app: &AppHandle, id: i64) -> Result<PromptSize, String> {
    let item = with_db(&app.state::<Db>(), |c| db::queue_item(c, id))?;
    let AgentSources { texts, saved } = agent_sources(app, &item)?;
    Ok(PromptSize { sources: sources(&texts), saved })
}

/// `texts` without the empty ones, largest first, each counted trimmed, as a rules file holds it.
pub(super) fn sources(texts: &[SourceText]) -> Vec<PromptSource> {
    let mut out: Vec<PromptSource> = texts
        .iter()
        .map(|t| (&t.name, t.text.trim()))
        .filter(|(_, text)| !text.is_empty())
        .map(|(name, text)| PromptSource { name: name.clone(), characters: text.chars().count(), lines: text.lines().count() })
        .collect();
    out.sort_by(|a, b| b.characters.cmp(&a.characters).then_with(|| a.name.cmp(&b.name)));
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
