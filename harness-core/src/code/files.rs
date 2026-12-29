//! The source files `harness code def` and `harness code refs` search.

use std::path::{Path, PathBuf};

use super::source::{self, Source};

/// The files under `dir` in a language source.rs reads that git does not ignore, tracked or not, outside folders of
/// build output and of dependencies that are often committed, as paths relative to `dir` in git's order.
pub fn source_files(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let listed = crate::git::run("git", dir, &["ls-files", "-z", "--cached", "--others", "--exclude-standard"])?;
    let skipped_folders = ["target", "node_modules", "vendor", ".venv", "venv", "__pycache__", "Pods", ".build"];
    let skipped = |p: &Path| p.components().any(|c| c.as_os_str().to_str().is_some_and(|c| skipped_folders.contains(&c)));
    Ok(listed
        .split('\0')
        .map(PathBuf::from)
        .filter(|p| source::is_source(p) && !skipped(p))
        .collect())
}

/// Each of those files whose text contains `word`, parsed, with its path relative to `dir`. A file that is listed but
/// gone or not UTF-8 is left out.
pub fn sources_containing(dir: &Path, word: &str) -> Result<Vec<(PathBuf, Source)>, String> {
    Ok(source_files(dir)?
        .into_iter()
        .filter_map(|path| {
            let text = std::fs::read_to_string(dir.join(&path)).ok().filter(|t| t.contains(word))?;
            Some((path.clone(), source::parse(&path, text)?))
        })
        .collect())
}
