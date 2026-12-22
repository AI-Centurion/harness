//! How the link to the relay is, as Settings, the Pair phone dialog and the status orb show it. A relay just deployed
//! takes a few seconds to answer at its address, so for the first 20 seconds of connecting the failures are kept back.

use std::time::{Duration, Instant};

use tauri::{AppHandle, Manager};

use super::super::Remote;

/// How long connecting may fail before the reason shows.
const GRACE: Duration = Duration::from_secs(20);
/// The longest wait between tries during GRACE.
const GRACE_WAIT: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum LinkState {
    #[default]
    Off,
    Connecting,
    Connected,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkStatus {
    pub state: LinkState,
    /// Why the last try failed.
    pub error: Option<String>,
    /// Seconds until the next try.
    pub retry_in: Option<u64>,
    /// When it started connecting; None in the other states.
    #[serde(skip)]
    pub since: Option<Instant>,
}

impl LinkStatus {
    /// Connecting, since `now` unless it already was.
    pub(super) fn connecting(self, now: Instant) -> Self {
        LinkStatus {
            state: LinkState::Connecting,
            since: self.since.or(Some(now)),
            ..self
        }
    }

    fn in_grace(&self, now: Instant) -> bool {
        self.since.is_some_and(|s| now.duration_since(s) < GRACE)
    }

    /// The wait before the next try: `backoff`, but short during GRACE.
    pub(super) fn wait(&self, backoff: Duration, now: Instant) -> Duration {
        if self.in_grace(now) {
            backoff.min(GRACE_WAIT)
        } else {
            backoff
        }
    }

    /// What the user sees: no failure during GRACE.
    fn shown(self, now: Instant) -> Self {
        if self.in_grace(now) {
            LinkStatus {
                error: None,
                retry_in: None,
                ..self
            }
        } else {
            self
        }
    }

    /// Whether to warn that nothing gets through, given what `shown` lets through.
    pub fn cut_off(&self) -> bool {
        match self.state {
            LinkState::Off => true,
            LinkState::Connecting => self.error.is_some(),
            LinkState::Connected => false,
        }
    }
}

pub fn link_status(app: &AppHandle) -> LinkStatus {
    raw_status(app).shown(Instant::now())
}

/// The status with the failures `link_status` keeps back.
pub(super) fn raw_status(app: &AppHandle) -> LinkStatus {
    app.state::<Remote>()
        .link
        .lock()
        .map(|l| l.clone())
        .unwrap_or_default()
}

pub(super) fn set_status(app: &AppHandle, status: LinkStatus) {
    if let Ok(mut link) = app.state::<Remote>().link.lock() {
        *link = status;
    }
}

/// Shows the link as connecting from now, as this Mac's room moves to another relay.
pub fn connecting_anew(app: &AppHandle) {
    set_status(app, LinkStatus::default().connecting(Instant::now()));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn failed(since: Instant) -> LinkStatus {
        LinkStatus {
            error: Some("refused".into()),
            retry_in: Some(9),
            ..LinkStatus::default().connecting(since)
        }
    }

    #[test]
    fn a_failure_shows_only_after_20_seconds_of_connecting() {
        let start = Instant::now();
        let early = failed(start).shown(start + Duration::from_secs(19));
        assert_eq!(
            (early.state, early.error.as_deref(), early.retry_in),
            (LinkState::Connecting, None, None)
        );
        assert!(!early.cut_off());
        let late = failed(start).shown(start + GRACE);
        assert_eq!(
            (late.error.as_deref(), late.retry_in),
            (Some("refused"), Some(9))
        );
        assert!(late.cut_off());
    }

    #[test]
    fn another_try_keeps_the_time_connecting_started() {
        let start = Instant::now();
        assert_eq!(failed(start).connecting(start + GRACE).since, Some(start));
    }

    #[test]
    fn tries_come_at_most_2_seconds_apart_until_the_failure_shows() {
        let start = Instant::now();
        let long = Duration::from_secs(16);
        assert_eq!(failed(start).wait(long, start), GRACE_WAIT);
        assert_eq!(failed(start).wait(long, start + GRACE), long);
    }
}
