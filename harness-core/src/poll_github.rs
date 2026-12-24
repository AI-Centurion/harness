//! Waiting for GitHub Actions without printing anything: the loop `harness-command pr --wait` and
//! `harness-command workflow-run --wait` share.

use std::time::{Duration, Instant};

/// How often a wait reads GitHub again, and when it gives up.
const POLL: Duration = Duration::from_secs(20);
const WAIT_LIMIT: Duration = Duration::from_secs(30 * 60);

/// How long a wait takes checks or runs that are not there yet as still to come, as GitHub may not list them yet.
pub const RUNS_APPEAR: Duration = Duration::from_secs(90);

/// What `read` gives, read every `POLL` until `pending` (given it and the time waited) says no or `WAIT_LIMIT` has
/// passed, with whether it gave up. A failed read while waiting (GitHub briefly unreachable) is tried again; only the
/// first one fails.
pub fn wait_while<T>(read: impl Fn() -> Result<T, String>, pending: impl Fn(&T, Duration) -> bool) -> Result<(T, bool), String> {
    wait_every(POLL, WAIT_LIMIT, read, pending)
}

/// `wait_while`, reading every `poll` for at most `limit`.
fn wait_every<T>(poll: Duration, limit: Duration, read: impl Fn() -> Result<T, String>, pending: impl Fn(&T, Duration) -> bool) -> Result<(T, bool), String> {
    let start = Instant::now();
    let mut latest = read()?;
    while pending(&latest, start.elapsed()) {
        if start.elapsed() >= limit {
            return Ok((latest, true));
        }
        std::thread::sleep(poll);
        if let Ok(fresh) = read() {
            latest = fresh;
        }
    }
    Ok((latest, false))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    const SOON: Duration = Duration::from_millis(1);
    const LONG: Duration = Duration::from_secs(60);

    #[test]
    fn it_reads_until_nothing_is_pending_and_tries_a_failed_read_again() {
        let reads = Cell::new(0);
        let read = || {
            reads.set(reads.get() + 1);
            if reads.get() == 2 { Err("unreachable".to_string()) } else { Ok(reads.get()) }
        };
        assert_eq!(wait_every(SOON, LONG, read, |n, _| *n < 4), Ok((4, false)));
    }

    #[test]
    fn a_first_read_that_fails_ends_the_wait() {
        assert_eq!(wait_every(SOON, LONG, || Err::<(), _>("no such run".to_string()), |_, _| true), Err("no such run".into()));
    }

    #[test]
    fn it_gives_up_at_the_limit_with_what_it_last_read() {
        assert_eq!(wait_every(SOON, Duration::ZERO, || Ok(1), |_, _| true), Ok((1, true)));
    }
}
