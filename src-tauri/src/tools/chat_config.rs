//! The MCP config file each chat's Claude gets, with its own token.

use super::*;

/// The chat Claude's `--allowedTools` value: every tool of its.
pub fn chat_allowed() -> String {
    chat::TOOLS
        .iter()
        .map(|t| format!("mcp__{CHAT_SERVER}__{}", t.name))
        .collect::<Vec<_>>()
        .join(",")
}

/// Makes chat `chat`'s Claude a new token, in place of any it had, and writes the config file it reads with
/// `--mcp-config`: the `/chat` route and that token. Returns the file's path.
pub fn chat_config(app: &AppHandle, chat: i64) -> Result<PathBuf, String> {
    let tools = app
        .try_state::<Tools>()
        .ok_or("Claude's tools did not start with Harness. Quit Harness and open it again.")?;
    let token = remote::new_token()?;
    let path = chat_config_file(app, chat)?;
    write_private(&path, &config(tools.port, CHAT_SERVER, "chat", &token))?;
    let mut chats = tools.chats.lock().unwrap_or_else(|e| e.into_inner());
    chats.retain(|_, c| *c != chat);
    chats.insert(token, chat);
    Ok(path)
}

/// Takes back chat `chat`'s token and deletes its config file: its Claude, if still running, reaches nothing.
pub fn forget_chat(app: &AppHandle, chat: i64) {
    if let Some(tools) = app.try_state::<Tools>() {
        tools
            .chats
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .retain(|_, c| *c != chat);
    }
    if let Ok(path) = chat_config_file(app, chat) {
        let _ = std::fs::remove_file(path);
    }
}

pub(super) fn chat_config_file(app: &AppHandle, chat: i64) -> Result<PathBuf, String> {
    Ok(crate::commands::settings::data_dir(app)?.join(format!("chat-mcp-{chat}.json")))
}
