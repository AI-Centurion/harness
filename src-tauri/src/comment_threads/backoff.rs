//! Waiting longer after each failure of a polled source: after `n` failures in a row it skips the next 2^n - 1 rounds,
//! up to `MAX_SKIPPED`, so a rate limit or an outage is not asked again every round.

/// The most rounds skipped in a row: half an hour at two minutes a round.
const MAX_SKIPPED: u32 = 15;

#[derive(Default)]
pub(super) struct Backoff {
    failures: u32,
    to_skip: u32,
}

impl Backoff {
    /// Runs `poll` unless this round is skipped; a failure is logged under `name`.
    pub(super) fn run(&mut self, name: &str, poll: impl FnOnce() -> Result<(), String>) {
        if self.to_skip > 0 {
            self.to_skip -= 1;
            return;
        }
        match poll() {
            Ok(()) => self.failures = 0,
            Err(e) => {
                eprintln!("{name}: {e}");
                self.failures += 1;
                self.to_skip = (2u32.saturating_pow(self.failures) - 1).min(MAX_SKIPPED);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_failure_doubles_the_wait_and_a_success_resets_it() {
        let mut backoff = Backoff::default();
        let mut ran = vec![];
        let results = [false, true, false, false, true, true, true, true];
        for (round, ok) in results.into_iter().enumerate() {
            backoff.run("test", || {
                ran.push(round);
                if ok { Ok(()) } else { Err("rate limit".into()) }
            });
        }
        // Fails at 0 and skips 1; fails again at 2 and skips 3 to 5; succeeds at 6, so 7 runs too.
        assert_eq!(ran, [0, 2, 6, 7]);
    }

    #[test]
    fn a_failure_after_a_success_skips_one_round_again() {
        let mut backoff = Backoff::default();
        let mut ran = vec![];
        let results = [false, true, true, false, true, true, true];
        for (round, ok) in results.into_iter().enumerate() {
            backoff.run("test", || {
                ran.push(round);
                if ok { Ok(()) } else { Err("rate limit".into()) }
            });
        }
        // Fails at 0 and skips 1; succeeds at 2; fails at 3 and skips only 4.
        assert_eq!(ran, [0, 2, 3, 5, 6]);
    }
}
