//! The source files `harness code def` and `harness code refs` search.

use std::path::{Path, PathBuf};

use super::source::{self, Source};

/// The Rust, TypeScript and TSX files under `dir` that git does not ignore, tracked or not, outside `target` and
/// `node_modules` folders, as paths relative to `dir` in git's order.
pub fn source_files(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let listed = crate::git::run(
        "git",
        dir,
        &[
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
        ],
    )?;
    let skipped = |p: &Path| {
        p.components()
            .any(|c| matches!(c.as_os_str().to_str(), Some("target" | "node_modules")))
    };
    Ok(listed
        .split('\0')
        .map(PathBuf::from)
        .filter(|p| source::language(p).is_some() && !skipped(p))
        .collect())
}

/// Each of those files whose text contains `word`, parsed, with its path relative to `dir`. A file that is listed but
/// gone or not UTF-8 is left out.
pub fn sources_containing(dir: &Path, word: &str) -> Result<Vec<(PathBuf, Source)>, String> {
    Ok(source_files(dir)?
        .into_iter()
        .filter_map(|path| {
            let text = std::fs::read_to_string(dir.join(&path))
                .ok()
                .filter(|t| t.contains(word))?;
            Some((path.clone(), source::parse(&path, text)?))
        })
        .collect())
}
