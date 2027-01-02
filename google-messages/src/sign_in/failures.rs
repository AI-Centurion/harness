//! What the phone's pairing error codes mean for the user (PROTOCOL.md 3.7).

pub fn pairing_failure(code: i64) -> String {
    match code {
        5 => "The wrong emoji was tapped on the phone. Try again.".into(),
        7 => "The sign-in was cancelled on the phone.".into(),
        2 | 3 | 6 => "The sign-in timed out. Try again.".into(),
        10 | 23 => "Another sign-in replaced this one.".into(),
        27 => "The sign-in was refused on the phone.".into(),
        other => format!("The pairing with the phone failed (code {other})."),
    }
}
