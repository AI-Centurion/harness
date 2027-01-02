//! Keeping Harness's copy of the inbox up to date: the inbox is checked once a minute, and after a failure less and
//! less often. A session LinkedIn ended, or one it wants a security check for, signs the account out.

mod inbox;
mod pages;

use std::time::Duration;

use crate::account::Account;
use crate::api::Pace;
use crate::exchange::Event;

pub fn run(account: &Account) {
    let mut failures = 0;
    let mut connected = false;
    account.output.state("connecting", "");
    while !account.is_ending() {
        let checked = inbox::check(account);
        account.keep_replaced_cookies();
        let wait = match checked {
            Ok(()) => {
                if !connected {
                    say_connected(account);
                }
                (connected, failures) = (true, 0);
                account.pace.between_checks
            }
            Err(failure) => {
                if let Some(why) = failure.ends_the_session() {
                    account.sign_out(why);
                    return;
                }
                (connected, failures) = (false, failures + 1);
                let wait = retry_wait(&account.pace, failures);
                log::warn!("checking the inbox failed: {}", failure.reason());
                account.output.state(
                    "disconnected",
                    &format!("{} {}", failure.reason(), trying_again_in(wait)),
                );
                wait
            }
        };
        if !account.wait(wait) {
            return;
        }
    }
}

/// Tells Harness the account is connected, with the member's name.
fn say_connected(account: &Account) {
    let name = account
        .session()
        .map(|s| s.account_name)
        .unwrap_or_default();
    account.output.emit(Event {
        account: name,
        ..Event::state("connected", "")
    });
}

/// The wait after `failures` failures in a row: the first retry time, doubled for each further one, up to the longest.
fn retry_wait(pace: &Pace, failures: u32) -> Duration {
    let doubled = pace
        .first_retry
        .saturating_mul(1 << failures.saturating_sub(1).min(16));
    doubled.min(pace.longest_retry)
}

fn trying_again_in(wait: Duration) -> String {
    match wait.as_secs().div_ceil(60) {
        0 | 1 => "Trying again in a minute.".into(),
        minutes => format!("Trying again in {minutes} minutes."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_failure_doubles_the_wait_up_to_the_longest() {
        let pace = Pace::linkedin();
        let minutes: Vec<u64> = (1..=6)
            .map(|n| retry_wait(&pace, n).as_secs() / 60)
            .collect();
        assert_eq!(minutes, [2, 4, 8, 16, 30, 30]);
        assert_eq!(retry_wait(&pace, 400), pace.longest_retry);
        assert_eq!(
            (
                trying_again_in(Duration::from_secs(5)),
                trying_again_in(Duration::from_secs(240))
            ),
            (
                "Trying again in a minute.".into(),
                "Trying again in 4 minutes.".into()
            )
        );
    }
}
