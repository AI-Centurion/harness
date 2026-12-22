//! The tool names, the MCP config file and its token, and starting the server.

use super::*;

/// The `--allowedTools` value: every tool that does not ask first.
pub fn allowed() -> String {
    TOOLS
        .iter()
        .filter(|t| !t.ask)
        .map(|t| format!("mcp__{SERVER}__{}", t.name))
        .collect::<Vec<_>>()
        .join(",")
}

/// Every tool's full name, including those that ask first: a persona's tool list must name them for a session to have them.
pub fn names() -> Vec<String> {
    TOOLS
        .iter()
        .map(|t| format!("mcp__{SERVER}__{}", t.name))
        .collect()
}

/// The `claude` flags that give a session these tools, or nothing when the server did not start.
pub fn flags(app: &AppHandle) -> Result<String, String> {
    if app.try_state::<Tools>().is_none() {
        return Ok(String::new());
    }
    Ok(format!(
        " --mcp-config {} --allowedTools {}",
        crate::tmux::shell_quote(&config_file(app)?.to_string_lossy()),
        crate::tmux::shell_quote(&allowed())
    ))
}

/// The config file Claude Code reads with `--mcp-config`. It holds the token, so only the user may read it.
/// Named for the in-app assistant it was first made for: conversations started by earlier versions read it by this name.
pub fn config_file(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(crate::commands::settings::data_dir(app)?.join("assistant-mcp.json"))
}

/// Binds the server on a free loopback port, writes the config file and starts serving. Called once, at app start.
/// The port and token of the last app start are kept, so a conversation started before a restart, which holds the
/// old config, still reaches the tools.
/// shortcut: when the old port is taken, a new one is bound and such a conversation has no tools until it restarts.
pub fn start(app: &AppHandle) -> Result<Tools, String> {
    let old = std::fs::read_to_string(config_file(app)?)
        .ok()
        .and_then(|t| previous(&t));
    let bind = |port| std::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, port));
    let listener = old
        .as_ref()
        .and_then(|(port, _)| bind(*port).ok())
        .map_or_else(|| bind(0), Ok)
        .map_err(|e| e.to_string())?;
    listener.set_nonblocking(true).map_err(|e| e.to_string())?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let token = match old {
        Some((_, token)) => token,
        None => remote::new_token()?,
    };
    write_private(&config_file(app)?, &config(port, SERVER, "mcp", &token))?;
    let chats = ChatTokens::default();
    let server = Server {
        app: app.clone(),
        hosts: [format!("127.0.0.1:{port}"), format!("localhost:{port}")],
        token,
        chats: chats.clone(),
    };
    tauri::async_runtime::spawn(serve(server, listener));
    Ok(Tools { port, chats })
}

/// An `--mcp-config` file's text: server `name` at `route` on `port`, called with `token`.
pub(super) fn config(port: u16, name: &str, route: &str, token: &str) -> String {
    json!({ "mcpServers": { (name): {
        "type": "http",
        "url": format!("http://127.0.0.1:{port}/{route}"),
        "headers": { "Authorization": format!("Bearer {token}") },
    }}})
    .to_string()
}

/// The port and token in a config file `start` wrote.
pub(super) fn previous(config: &str) -> Option<(u16, String)> {
    let server = &serde_json::from_str::<Value>(config).ok()?["mcpServers"][SERVER];
    let port = server["url"]
        .as_str()?
        .strip_prefix("http://127.0.0.1:")?
        .strip_suffix("/mcp")?
        .parse()
        .ok()?;
    let token = server["headers"]["Authorization"]
        .as_str()?
        .strip_prefix("Bearer ")?;
    (!token.is_empty()).then(|| (port, token.to_string()))
}

pub(super) fn write_private(path: &Path, text: &str) -> Result<(), String> {
    let fail = |e: std::io::Error| format!("Could not write the Harness tools' settings file: {e}");
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(path)
        .map_err(fail)?;
    // `mode` applies only to a new file.
    f.set_permissions(std::fs::Permissions::from_mode(0o600))
        .map_err(fail)?;
    f.write_all(text.as_bytes()).map_err(fail)
}
