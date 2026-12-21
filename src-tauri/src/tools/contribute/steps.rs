//! The steps of a build that went through, so a failure says what already happened and a retry is known to be safe.

/// The steps done so far, in order.
#[derive(Default)]
pub(super) struct Steps(Vec<String>);

impl Steps {
    pub fn done(&mut self, step: String) {
        self.0.push(step);
    }

    /// `error`, followed by the steps already done when there are any.
    pub fn failed(&self, error: String) -> String {
        if self.0.is_empty() {
            return error;
        }
        format!("{}. Already done: {}. Building again is safe: it reuses the fork and posts no second comment.", error.trim_end_matches('.'), self.0.join("; "))
    }
}
