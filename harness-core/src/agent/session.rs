//! Whether an agent outlived the Mac's login session it started in. Logging out ends that session's link to the
//! system's services (name lookups, `launchctl`, browsers); a process that survives the logout keeps the dead link for
//! good, so only starting it again from the current session mends it.

use super::*;

/// Whether agent `handle` runs but started before the current login, `login_age` seconds ago (`login_age`).
pub fn stranded(handle: &str, login_age: u64) -> bool {
    group(handle)
        .and_then(age)
        .is_some_and(|age| age > login_age)
}

/// How many seconds ago the current login began: the age of this user's `loginwindow`, which each login starts
/// afresh. None where there is none: not a Mac, or no one logged in. Read from `ps` alone, which works in a login session
/// that has ended too (`pgrep` and user names do not).
pub fn login_age() -> Option<u64> {
    let out = Command::new("ps")
        .args(["-ax", "-o", "uid=,etime=,comm="])
        .output()
        .ok()?;
    // SAFETY: getuid(2) cannot fail.
    youngest_login(&String::from_utf8_lossy(&out.stdout), unsafe {
        libc::getuid()
    })
}

/// The age of the youngest `loginwindow` of user `uid` in `ps` lines of `uid etime command`.
pub(super) fn youngest_login(ps: &str, uid: u32) -> Option<u64> {
    let logins = ps.lines().filter_map(|line| {
        let mut fields = line.split_whitespace();
        let owner: u32 = fields.next()?.parse().ok()?;
        let elapsed = fields.next()?;
        let command = fields.collect::<Vec<_>>().join(" ");
        (owner == uid && command.rsplit('/').next() == Some("loginwindow"))
            .then(|| parse_elapsed(elapsed))
            .flatten()
    });
    logins.min()
}

/// How many seconds process `pid` has run.
fn age(pid: i32) -> Option<u64> {
    let out = Command::new("ps")
        .args(["-o", "etime=", "-p", &pid.to_string()])
        .output()
        .ok()?;
    parse_elapsed(&String::from_utf8_lossy(&out.stdout))
}

/// `ps`'s elapsed time, `[[dd-]hh:]mm:ss`, in seconds.
pub(super) fn parse_elapsed(text: &str) -> Option<u64> {
    let text = text.trim();
    let (days, clock) = text
        .split_once('-')
        .map_or(Ok((0, text)), |(d, c)| d.parse().map(|d| (d, c)))
        .ok()?;
    let parts: Vec<u64> = clock
        .split(':')
        .map(str::parse)
        .collect::<Result<_, _>>()
        .ok()?;
    if !(2..=3).contains(&parts.len()) {
        return None;
    }
    Some(days * 86_400 + parts.iter().fold(0, |total, part| total * 60 + part))
}
