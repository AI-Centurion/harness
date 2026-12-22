//! Trusting the working tree and build cache folders in Claude Code's config.

use super::*;

/// Marks the pool of working trees (git.rs `pool`), where the rules put every working tree, and the build caches their
/// `target` links lead to (git.rs `caches_root`), which every session gets as an additional directory, as trusted in
/// Claude Code's config (`$CLAUDE_CONFIG_DIR/.claude.json`, else `~/.claude.json`), so a session given a new tree with
/// `--add-dir` does not stop on Claude Code's folder trust dialog: Claude Code takes trust from the nearest trusted
/// parent of a folder outside a repository, as a new tree's folder is until the agent adds the tree. Every account
/// shares that config.
// shortcut: read, change and rename while Claude Code may be writing the same file; a write it makes in between is
// lost. Done once, as later starts find the key set; make it a lock if Claude Code ever publishes one.
pub fn trust_worktrees(home: &Path) -> Result<(), String> {
    let file = std::env::var_os("CLAUDE_CONFIG_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.into())
        .join(".claude.json");
    let mut config = match std::fs::read(&file) {
        Ok(b) => serde_json::from_slice(&b).map_err(|e| format!("{}: {e}", file.display()))?,
        Err(e) if e.kind() == ErrorKind::NotFound => serde_json::json!({}),
        Err(e) => return Err(e.to_string()),
    };
    let mut changed = false;
    for root in [crate::git::pool(home), crate::git::caches_root(home)] {
        changed |= trust(&mut config, &made_canonical(&root)?);
    }
    if !changed {
        return Ok(());
    }
    let temp = file.with_extension("json.harness");
    let mut f = std::fs::OpenOptions::new();
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut f, 0o600);
    f.write(true)
        .create(true)
        .truncate(true)
        .open(&temp)
        .and_then(|mut f| {
            f.write_all(
                serde_json::to_string_pretty(&config)
                    .unwrap_or_default()
                    .as_bytes(),
            )
        })
        .and_then(|_| std::fs::rename(&temp, &file))
        .map_err(|e| e.to_string())
}

/// `dir`, created if missing, with its links resolved, as Claude Code keys its config by it.
fn made_canonical(dir: &Path) -> Result<String, String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    Ok(dir
        .canonicalize()
        .map_err(|e| e.to_string())?
        .to_string_lossy()
        .into_owned())
}

/// Sets `projects[dir].hasTrustDialogAccepted` in `config`, keeping every other key; false when it was set already.
pub(super) fn trust(config: &mut serde_json::Value, dir: &str) -> bool {
    let Some(config) = config.as_object_mut() else {
        return false;
    };
    let projects = config
        .entry("projects")
        .or_insert_with(|| serde_json::json!({}));
    let Some(project) = projects
        .as_object_mut()
        .map(|p| p.entry(dir).or_insert_with(|| serde_json::json!({})))
    else {
        return false;
    };
    if project.get("hasTrustDialogAccepted") == Some(&serde_json::Value::Bool(true)) {
        return false;
    }
    project
        .as_object_mut()
        .map(|p| p.insert("hasTrustDialogAccepted".into(), true.into()))
        .is_some()
}
