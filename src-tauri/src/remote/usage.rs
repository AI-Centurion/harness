//! Each paired phone's bytes through the relay today. The link asks the relay for its usage report (relay/src/
//! protocol.ts `Usage`) as it connects and with each ping, and keeps the last one; the report names each phone by the
//! key this Mac admitted it by, which is the key in the paired list.

use serde::{Deserialize, Serialize};

use super::*;

/// The relay's usage report: its daily quota per phone, when the counts start again (Unix seconds, midnight UTC),
/// and each phone that used the relay today.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Report {
    quota: u64,
    resets_at: i64,
    devices: Vec<DeviceBytes>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
struct DeviceBytes {
    device: String,
    bytes: u64,
}

/// One paired phone's line in the usage panel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PhoneUsage {
    pub name: String,
    pub bytes: u64,
    pub quota: u64,
    pub resets_at: i64,
}

const DAY: i64 = 24 * 60 * 60;

pub(super) fn save_report(app: &AppHandle, report: Report) {
    if let Ok(mut last) = app.state::<Remote>().usage.lock() {
        *last = Some(report);
    }
}

/// Each paired phone's usage, from the relay's last report; nothing before the relay has sent one.
pub fn phone_usage(app: &AppHandle, paired: &[shared::Device]) -> Vec<PhoneUsage> {
    let report = app
        .state::<Remote>()
        .usage
        .lock()
        .ok()
        .and_then(|r| r.clone());
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    usage_lines(paired, report.as_ref(), now)
}

/// One line per phone with full or read access, in the paired list's order. A report from an earlier UTC day counts
/// as none: the relay has started again from zero.
pub(super) fn usage_lines(
    paired: &[shared::Device],
    report: Option<&Report>,
    now: i64,
) -> Vec<PhoneUsage> {
    let Some(report) = report else { return vec![] };
    let stale = report.resets_at <= now;
    let resets_at = if stale {
        now - now.rem_euclid(DAY) + DAY
    } else {
        report.resets_at
    };
    let bytes = |key: &str| {
        if stale {
            0
        } else {
            report
                .devices
                .iter()
                .find(|d| d.device == key)
                .map_or(0, |d| d.bytes)
        }
    };
    paired
        .iter()
        .filter(|d| d.access == "full" || d.access == "read")
        .map(|d| PhoneUsage {
            name: d.name.clone(),
            bytes: bytes(&d.key),
            quota: report.quota,
            resets_at,
        })
        .collect()
}

#[cfg(test)]
#[path = "usage_tests.rs"]
mod tests;
