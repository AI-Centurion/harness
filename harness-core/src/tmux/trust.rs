//! Trusting the working tree folders in Claude Code's config.

use super::*;

/// Marks the two pools of working trees (git.rs `worker_pool`, `conversation_pool`), where the rules put every working tree, as trusted in Claude Code's config
/// (`$CLAUDE_CONFIG_DIR/.claude.json`, else `~/.claude.json`), so a session given a new tree with `--add-dir` does not
/// stop on Claude Code's folder trust dialog: Claude Code takes trust from the nearest trusted parent of a folder
/// outside a repository, as a new tree's folder is until the agent adds the tree. Every account shares that config.
// shortcut: read, change and rename while Claude Code may be writing the same file; a write it makes in between is
// lost. Done once, as later starts find the key set; make it a lock if Claude Code ever publishes one.
pub fn trust_worktrees(home: &Path) -> Result<(), String> {
    let file = std::env::var_os("CLAUDE_CONFIG_DIR").map(PathBuf::from).unwrap_or_else(|| home.into()).join(".claude.json");
    let config = match std::fs::read(&file) {
        Ok(b) => serde_json::from_slice(&b).map_err(|e| format!("{}: {e}", file.display()))?,
        Err(e) if e.kind() == ErrorKind::NotFound => serde_json::json!({}),
        Err(e) => return Err(e.to_string()),
    };
    let mut changed = None;
    for root in [crate::git::worker_pool(home), crate::git::conversation_pool(home)] {
        std::fs::create_dir_all(&root).map_err(|e| e.to_string())?;
        let root = root.canonicalize().map_err(|e| e.to_string())?;
        changed = trusted(changed.clone().unwrap_or_else(|| config.clone()), &root.to_string_lossy()).or(changed);
    }
    let Some(config) = changed else { return Ok(()) };
    let temp = file.with_extension("json.harness");
    let mut f = std::fs::OpenOptions::new();
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut f, 0o600);
    f.write(true).create(true).truncate(true).open(&temp)
        .and_then(|mut f| f.write_all(serde_json::to_string_pretty(&config).unwrap_or_default().as_bytes()))
        .and_then(|_| std::fs::rename(&temp, &file))
        .map_err(|e| e.to_string())
}

/// `config` with `projects[dir].hasTrustDialogAccepted` set, keeping every other key; None when it is set already.
pub(super) fn trusted(mut config: serde_json::Value, dir: &str) -> Option<serde_json::Value> {
    let projects = config.as_object_mut()?.entry("projects").or_insert_with(|| serde_json::json!({}));
    let project = projects.as_object_mut()?.entry(dir).or_insert_with(|| serde_json::json!({}));
    if project.get("hasTrustDialogAccepted") == Some(&serde_json::Value::Bool(true)) {
        return None;
    }
    project.as_object_mut()?.insert("hasTrustDialogAccepted".into(), true.into());
    Some(config)
}
