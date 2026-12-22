//! How long a queue item spent in each state, from its events.

use super::*;

/// One row of `queue_events`, with its times in Unix seconds; `started` and `finished` for a `checks_run` only.
pub struct Event {
    pub kind: String,
    pub detail: Option<String>,
    pub at: f64,
    pub started: Option<f64>,
    pub finished: Option<f64>,
}

/// An item's times in seconds, and how often the user touched it, worked out from its events (`times`).
#[derive(Serialize, Default, Debug, PartialEq)]
pub struct Times {
    /// Created to archived (or now).
    pub total: f64,
    /// In the queue, waiting for a worker.
    pub queued: f64,
    /// A worker running, summed over its attempts.
    pub working: f64,
    /// Waiting for the user: proposed, on hold, failed, stopped or in review (its pull request waiting for a merge), and
    /// each question until it was answered.
    pub waiting: f64,
    /// The pull request in conflict with its base until the conflict cleared.
    pub conflict: f64,
    /// Each question to the user, until answered.
    pub questions: Vec<f64>,
    /// GitHub Actions: each run's first start to last finish, summed; how many runs, and how many failed.
    pub checks: f64,
    pub checks_runs: i64,
    pub checks_failed: i64,
    /// From a failed run's finish to the next run's start: the time spent fixing it.
    pub fixing: f64,
    /// The user's actions on the item, by kind (add, answer, message, restart, stop, merge, discard, ...).
    pub touches: std::collections::BTreeMap<String, i64>,
}

/// Adds `span` seconds spent in `state` to the figure it counts toward.
pub(super) fn add_span(t: &mut Times, state: Option<&str>, span: f64) {
    match state {
        Some("queued") => t.queued += span,
        Some("working") => t.working += span,
        Some("proposed" | "hold" | "failed" | "work_failed" | "stopped" | "review") => {
            t.waiting += span
        }
        _ => {}
    }
}

/// Works out an item's `Times` from its events in time order; spans still open end at `now`.
pub fn times(events: &[Event], now: f64) -> Times {
    let mut t = Times::default();
    let end = events
        .iter()
        .find(|e| e.kind == "archived")
        .map_or(now, |e| e.at);
    t.total = end - events.first().map_or(end, |e| e.at);
    let (mut state, mut since) = (None::<&str>, 0.0);
    let (mut asked, mut conflict, mut failed_at) = (None, None, None::<f64>);
    for e in events {
        match e.kind.as_str() {
            "created" | "report" | "note" | "renamed" => {}
            "asked" => asked = asked.or(Some(e.at)),
            "answered" => {
                if let Some(a) = asked.take() {
                    t.questions.push(e.at - a);
                }
            }
            "conflict" => conflict = conflict.or(Some(e.at)),
            "conflict_cleared" => t.conflict += conflict.take().map_or(0.0, |c| e.at - c),
            "checks_run" => {
                let (Some(a), Some(b)) = (e.started, e.finished) else {
                    continue;
                };
                t.checks += b - a;
                t.checks_runs += 1;
                t.fixing += failed_at.take().map_or(0.0, |f| (a - f).max(0.0));
                let passed = e
                    .detail
                    .as_deref()
                    .and_then(|d| serde_json::from_str::<serde_json::Value>(d).ok())
                    .is_some_and(|d| d["passed"] == true);
                if !passed {
                    t.checks_failed += 1;
                    failed_at = Some(b);
                }
            }
            "action" => {
                *t.touches
                    .entry(e.detail.clone().unwrap_or_default())
                    .or_default() += 1
            }
            // A state entered, or the item archived: the state it leaves gets its span.
            kind if e.at <= end => {
                add_span(&mut t, state, e.at - since);
                (state, since) = (if kind == "archived" { None } else { Some(kind) }, e.at);
            }
            _ => {}
        }
    }
    add_span(&mut t, state, end - since);
    // A question or conflict still open when the item ended counts up to its end.
    t.questions.extend(asked.map(|a| end - a));
    t.conflict += conflict.map_or(0.0, |c| end - c);
    t.waiting += t.questions.iter().sum::<f64>();
    t
}
