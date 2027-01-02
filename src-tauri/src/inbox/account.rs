//! How far linking an account that Harness reads itself is (Gmail, iPhone Messages), and which link the work in progress
//! belongs to.

use super::helper::Status;

pub struct Account {
    pub status: Status,
    /// Counts links and unlinks, so that what an earlier one started ends and saves nothing more.
    pub run: u64,
}

impl Account {
    pub fn unlinked() -> Account {
        Account { status: with_state("unlinked", None), run: 0 }
    }

    /// Shows `status`, unless `run` has ended; whether it has not.
    pub fn show(&mut self, run: u64, status: Status) -> bool {
        let is_current = self.run == run;
        if is_current {
            self.status = status;
        }
        is_current
    }

    /// Starts a new run that shows `state`, unless the account is linked or being linked.
    pub fn begin(&mut self, state: &str) -> Option<u64> {
        if self.status.state != "unlinked" {
            return None;
        }
        self.replace_run(state);
        Some(self.run)
    }

    /// Ends the run there is for a new one, which shows `state`.
    pub fn replace_run(&mut self, state: &str) {
        self.run += 1;
        self.status = with_state(state, None);
    }
}

pub fn with_state(state: &str, error: Option<String>) -> Status {
    Status { state: state.into(), code: None, emoji: None, account: None, error }
}
