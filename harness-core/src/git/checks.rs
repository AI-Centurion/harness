//! The checks of a pull request's head, read from its status rollup.

use super::*;

/// Reduces a pull request's check runs and commit statuses (on head commit `head`) to `{state, failing, running}`:
/// state is pending, passed, failed or none (no checks, and the commit was first read over `NOT_YET_REPORTED` ago),
/// failing the names of up to three failed checks, running the names of all checks still running. A failure wins over checks still running in
/// `state`: the build is already broken, so it is worth looking at now.
pub fn checks(rollup: &[Value], head: &Value) -> Value {
    let (mut running, mut failing) = (Vec::new(), Vec::new());
    for c in rollup {
        match run_state(c) {
            "running" => running.push(check_name(c)),
            "passed" => {}
            _ => failing.push(check_name(c)),
        }
    }
    let state = match () {
        _ if rollup.is_empty() => {
            let mut seen = FIRST_SEEN.lock().unwrap_or_else(|e| e.into_inner());
            let first = *seen
                .entry(head.as_str().unwrap_or("").to_string())
                .or_insert_with(Instant::now);
            if first.elapsed() < NOT_YET_REPORTED {
                "pending"
            } else {
                "none"
            }
        }
        _ if !failing.is_empty() => "failed",
        _ if !running.is_empty() => "pending",
        _ => "passed",
    };
    failing.truncate(3);
    serde_json::json!({ "state": state, "failing": failing, "running": running })
}

pub(super) fn check_name(c: &Value) -> String {
    c["name"]
        .as_str()
        .or(c["context"].as_str())
        .unwrap_or("?")
        .to_string()
}

/// A check run's or commit status's state as GitHub gives it: a commit status has a state; a check run has a
/// status, then a conclusion once completed.
pub(super) fn raw_state(c: &Value) -> &str {
    let s = |k: &str| c[k].as_str().unwrap_or("");
    if c["__typename"] == "StatusContext" {
        s("state")
    } else if s("status") != "COMPLETED" {
        "PENDING"
    } else {
        s("conclusion")
    }
}

/// A check run's or commit status's state: running, passed or failed.
pub(super) fn run_state(c: &Value) -> &'static str {
    match raw_state(c) {
        "PENDING" | "EXPECTED" => "running",
        // Neutral, skipped and stale (abandoned by GitHub) checks neither pass nor fail.
        "SUCCESS" | "NEUTRAL" | "SKIPPED" | "STALE" => "passed",
        // FAILURE, ERROR, CANCELLED, TIMED_OUT, ACTION_REQUIRED, STARTUP_FAILURE, or a value
        // GitHub adds later: anything not known to be fine.
        _ => "failed",
    }
}

/// One `{name, state, result, step}` per check run and commit status: state is running, passed or failed; result,
/// for display, also tells skipped (skipped, neutral or stale) and cancelled apart; and step the step a running
/// GitHub Actions job is on, which `step` reads from the job id in its `detailsUrl`; else the name.
pub fn runs(rollup: &[Value], step: impl Fn(&str) -> Option<String>) -> Value {
    rollup
        .iter()
        .map(|c| {
            let (name, state) = (check_name(c), run_state(c));
            let job = c["detailsUrl"].as_str().and_then(|u| u.split("/job/").nth(1)).and_then(|j| j.split(['/', '?', '#']).next());
            let step = job.filter(|j| state == "running" && !j.is_empty() && j.bytes().all(|b| b.is_ascii_digit())).and_then(&step);
            let result = match raw_state(c) {
                "SKIPPED" | "NEUTRAL" | "STALE" => "skipped",
                "CANCELLED" => "cancelled",
                _ => state,
            };
            serde_json::json!({ "name": name, "state": state, "result": result, "step": step.unwrap_or_else(|| name.clone()), "startedAt": c["startedAt"], "completedAt": c["completedAt"] })
        })
        .collect()
}
