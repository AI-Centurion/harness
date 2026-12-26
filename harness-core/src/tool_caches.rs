//! The caches of tools agents use that keep growing: Go's build cache, which Go never trims below its own five-day age
//! limit (once 23 GB, leaving 593 MB free), and uv's package cache, which uv never trims. Harness empties each with the
//! tool's own command when it passes its limit. No Tauri.

use std::path::Path;

/// A tool's cache, and how to find and empty it with the tool itself.
pub struct ToolCache {
    /// What the log calls it.
    title: &'static str,
    program: &'static str,
    /// The arguments that make `program` print the cache's folder.
    folder_args: &'static [&'static str],
    /// The arguments that make `program` empty the cache.
    clean_args: &'static [&'static str],
    /// The bytes above which `trim` empties it.
    limit: u64,
}

/// Every cache Harness keeps within a limit.
pub const TOOL_CACHES: [ToolCache; 2] = [
    ToolCache { title: "Go build cache", program: "go", folder_args: &["env", "GOCACHE"], clean_args: &["clean", "-cache"], limit: 10_000_000_000 },
    // uv waits for its running commands before it empties the cache, so an environment in use stays.
    ToolCache { title: "uv cache", program: "uv", folder_args: &["cache", "dir"], clean_args: &["cache", "clean"], limit: 5_000_000_000 },
];

impl ToolCache {
    /// Empties the cache when it is over its limit, using the program in `path` (a PATH). Returns a line saying what it
    /// did, or why it could not; None when the program is not installed, the cache has no folder, or it is within the
    /// limit.
    pub fn trim(&self, path: &str) -> Option<String> {
        let program = crate::search_path::find(path, self.program)?;
        let run = |args: &[&str]| crate::git::run(program.to_str().unwrap_or_default(), Path::new("/"), args);
        let folder = run(self.folder_args).ok()?.trim().to_string();
        let folder = Path::new(&folder);
        let before = disk_size(folder).filter(|&b| b > self.limit)?;
        let found = format!("{}: {:.1} GB, over {:.0} GB", self.title, gigabytes(before), gigabytes(self.limit));
        Some(match run(self.clean_args) {
            Ok(_) => format!("{found}; emptied it, now {:.1} GB.", gigabytes(disk_size(folder).unwrap_or(0))),
            Err(e) => format!("{found}; `{} {}` failed: {e}", self.program, self.clean_args.join(" ")),
        })
    }
}

/// `bytes` in decimal gigabytes, as Finder counts them.
pub(crate) fn gigabytes(bytes: u64) -> f64 {
    bytes as f64 / 1e9
}

/// The bytes the folder `folder` takes on disk, as `du -sk` counts them; None when it is missing or `du` fails.
pub fn disk_size(folder: &Path) -> Option<u64> {
    let out = crate::git::run("du", Path::new("/"), &["-sk", folder.to_str()?]).ok()?;
    Some(out.split_whitespace().next()?.parse::<u64>().ok()? * 1024)
}

#[cfg(test)]
mod tests;
