use super::*;

fn device(key: &str, name: &str, access: &str) -> shared::Device {
    shared::Device {
        key: key.into(),
        name: name.into(),
        access: access.into(),
        added_at: String::new(),
    }
}

const MIDNIGHT: i64 = 1_782_950_400;

fn report() -> Report {
    serde_json::from_value(serde_json::json!({
        "quota": 1000,
        "resetsAt": MIDNIGHT,
        "devices": [{ "device": "pixel", "bytes": 250, "quota": 1000, "resetsAt": MIDNIGHT }],
    }))
    .unwrap()
}

#[test]
fn each_paired_phone_gets_its_bytes_from_the_report_and_none_when_absent() {
    let paired = [
        device("pixel", "Pixel 10", "full"),
        device("ipad", "iPad", "read"),
        device("new", "Asking", "asking"),
    ];
    let line = |name: &str, bytes| PhoneUsage {
        name: name.into(),
        bytes,
        quota: 1000,
        resets_at: MIDNIGHT,
    };
    assert_eq!(
        usage_lines(&paired, Some(&report()), MIDNIGHT - 3600),
        vec![line("Pixel 10", 250), line("iPad", 0)]
    );
}

#[test]
fn no_report_gives_no_lines() {
    assert_eq!(
        usage_lines(&[device("pixel", "Pixel 10", "full")], None, 0),
        vec![]
    );
}

#[test]
fn a_report_from_an_earlier_day_counts_as_zero_until_the_next_midnight() {
    let lines = usage_lines(
        &[device("pixel", "Pixel 10", "full")],
        Some(&report()),
        MIDNIGHT + 60,
    );
    assert_eq!(
        lines,
        vec![PhoneUsage {
            name: "Pixel 10".into(),
            bytes: 0,
            quota: 1000,
            resets_at: MIDNIGHT + DAY
        }]
    );
}
