//! Waiting out GitHub's rate limit.

use super::*;

/// Until when (seconds since 1970) GitHub refuses this login's GraphQL calls; 0 when it does not.
pub(super) static LIMITED_UNTIL: Mutex<u64> = Mutex::new(0);

pub(super) fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Whether GitHub's hourly limit for this login is used up, so every read of pull requests fails until it resets.
pub fn hourly_limit_used_up() -> bool {
    now() < *LIMITED_UNTIL.lock().unwrap_or_else(|e| e.into_inner())
}

/// Err with the sentence the page shows while GitHub's hourly limit is used up.
pub(super) fn limited() -> Result<(), String> {
    if !hourly_limit_used_up() {
        return Ok(());
    }
    let until = *LIMITED_UNTIL.lock().unwrap_or_else(|e| e.into_inner());
    // `date -r` is the macOS form; the app runs only there.
    let at = run("date", Path::new("/"), &["-r", &until.to_string(), "+%H:%M"]).map(|t| t.trim().to_string());
    let at = at.unwrap_or_else(|_| format!("in {} minutes", until.saturating_sub(now()).div_ceil(60)));
    Err(format!("GitHub's hourly limit for this login is used up; pull requests refresh again at {at}."))
}

/// `result`, except that GitHub's rate-limit refusal stops the polled reads until the limit resets
/// (`limited` then gives the reason).
pub(super) fn limit<T>(cwd: &Path, result: Result<T, String>) -> Result<T, String> {
    match result {
        Err(e) if e.to_lowercase().contains("rate limit") => {
            let until = limit_reset(cwd).filter(|&t| t > now()).unwrap_or(now() + 60);
            *LIMITED_UNTIL.lock().unwrap_or_else(|e| e.into_inner()) = until;
            Err(limited().err().unwrap_or(e))
        }
        r => r,
    }
}

/// When GitHub's GraphQL limit for this login resets, from the headers of a refused request (free while
/// refused); None if the limit is not used up (another limit, such as too many requests a minute).
pub(super) fn limit_reset(cwd: &Path) -> Option<u64> {
    let out = Command::new("gh")
        .args(["api", "-i", "graphql", "-f", "query={viewer{login}}"])
        .current_dir(cwd)
        .stdin(Stdio::null())
        .env("GH_PROMPT_DISABLED", "1")
        .output()
        .ok()?;
    let head = String::from_utf8_lossy(&out.stdout).to_lowercase();
    let header = |name: &str| head.lines().find_map(|l| l.strip_prefix(name)).and_then(|v| v.trim().parse::<u64>().ok());
    (header("x-ratelimit-remaining:")? == 0).then(|| header("x-ratelimit-reset:")).flatten()
}
