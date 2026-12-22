//! Go's build cache, which Go never trims below its own five-day age limit, so agents building Go fill the disk with
//! it (once 23 GB, leaving 593 MB free). Harness empties it with `go clean -cache` when it passes `LIMIT`. No Tauri.

use std::path::Path;

/// The size above which `trim` empties Go's build cache.
pub const LIMIT: u64 = 10_000_000_000;

/// Empties Go's build cache when it is over `limit` bytes, using the `go` in `path` (a PATH): the folder `go env GOCACHE`
/// names, as `~/Library/Caches/go-build`. Returns a line saying what it did, or why it could not; None when Go is not
/// installed, the cache has no folder, or it is within `limit`.
pub fn trim(path: &str, limit: u64) -> Option<String> {
    let go = crate::search_path::find(path, "go")?;
    let go = go.to_str()?;
    let cache = crate::git::run(go, Path::new("/"), &["env", "GOCACHE"])
        .ok()?
        .trim()
        .to_string();
    let cache = Path::new(&cache);
    let before = disk_size(cache).filter(|&b| b > limit)?;
    let found = format!(
        "Go build cache: {:.1} GB, over {:.0} GB",
        gigabytes(before),
        gigabytes(limit)
    );
    Some(
        match crate::git::run(go, Path::new("/"), &["clean", "-cache"]) {
            Ok(_) => format!(
                "{found}; emptied it, now {:.1} GB.",
                gigabytes(disk_size(cache).unwrap_or(0))
            ),
            Err(e) => format!("{found}; `go clean -cache` failed: {e}"),
        },
    )
}

/// `bytes` in decimal gigabytes, as Finder counts them.
fn gigabytes(bytes: u64) -> f64 {
    bytes as f64 / 1e9
}

/// The bytes the folder `folder` takes on disk, as `du -sk` counts them; None when it is missing or `du` fails.
pub fn disk_size(folder: &Path) -> Option<u64> {
    let out = crate::git::run("du", Path::new("/"), &["-sk", folder.to_str()?]).ok()?;
    Some(out.split_whitespace().next()?.parse::<u64>().ok()? * 1024)
}

#[cfg(test)]
mod tests;
