//! The projects a Slack, WhatsApp or text conversation is about, as Bring in Claude tells Claude about them.

use rusqlite::Connection;

use crate::db;

/// A project the conversation is about, and the folders of its contexts.
pub struct ConversationProject {
    pub name: String,
    pub folders: Vec<String>,
}

/// The projects with these `ids`, in that order; archived ones too, as the user may pick them.
pub fn find(conn: &Connection, ids: &[String]) -> Result<Vec<ConversationProject>, String> {
    let all = db::list_projects(conn, true)?;
    let project = |p: &db::Project| ConversationProject { name: p.name.clone(), folders: p.project_contexts.iter().map(|f| f.path.clone()).collect() };
    Ok(ids.iter().filter_map(|wanted| all.iter().find(|p| &p.id == wanted)).map(project).collect())
}

/// One line per project, with its folders.
pub fn lines(projects: &[ConversationProject]) -> String {
    let line = |p: &ConversationProject| if p.folders.is_empty() { format!("- {}", p.name) } else { format!("- {}: {}", p.name, p.folders.join(", ")) };
    projects.iter().map(line).collect::<Vec<_>>().join("\n")
}
