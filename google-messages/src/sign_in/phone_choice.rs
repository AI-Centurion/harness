//! Choosing the phone among the account's devices (PROTOCOL.md 3.4).

use crate::wire::JsonFields;

#[derive(Clone, Debug, PartialEq)]
pub struct Candidate {
    pub registration_id: String,
    pub phone_id: u64,
    /// Microseconds since 1970; 0 when unknown.
    pub last_seen: i64,
}

const PHONE_KIND: i64 = 1;
const ANDROID_PHONES: [i64; 2] = [1, 4];
const RECENT_MICROS: i64 = 48 * 60 * 60 * 1_000_000;

/// The phones in the device data of a sign-in reply, the most recently active first.
pub fn candidates(device_data: JsonFields) -> Vec<Candidate> {
    let list_a = device_data.messages(2);
    let mut found: Vec<Candidate> = Vec::new();
    for entry in device_data.messages(3) {
        let registration_id = entry.binary_text(1);
        let phone = entry.binary_message(8);
        let in_list_a = list_a
            .iter()
            .any(|a| a.binary_text(1) == registration_id && a.int(7) != 0);
        let taken = found.iter().any(|c| c.registration_id == registration_id);
        if registration_id.is_empty()
            || taken
            || !ANDROID_PHONES.contains(&entry.int(3))
            || phone.int(1) == 0
            || (phone.int(2) == 0 && !in_list_a)
        {
            continue;
        }
        found.push(Candidate {
            registration_id,
            phone_id: phone.int(2) as u64,
            last_seen: entry.int(7),
        });
    }
    for entry in list_a {
        let registration_id = entry.binary_text(1);
        if entry.int(4) == PHONE_KIND
            && !registration_id.is_empty()
            && !found.iter().any(|c| c.registration_id == registration_id)
        {
            found.push(Candidate {
                registration_id,
                phone_id: 0,
                last_seen: 0,
            });
        }
    }
    found.sort_by_key(|c| std::cmp::Reverse(c.last_seen));
    found
}

/// The phone to pair with. `saved_phone_id` is 0 at a first sign-in; `paired_at` in milliseconds and `now` in
/// microseconds since 1970.
pub fn choose(
    candidates: &[Candidate],
    saved_phone_id: u64,
    paired_at: i64,
    now: i64,
) -> Result<Candidate, String> {
    let Some(first) = candidates.first() else {
        return Err("No phone was found on this Google account. Check that Google Messages is on the phone and that \"Device pairing\" is on.".into());
    };
    if saved_phone_id == 0 {
        return Ok(first.clone());
    }
    if let Some(same) = candidates.iter().find(|c| c.phone_id == saved_phone_id) {
        return Ok(same.clone());
    }
    candidates
        .iter()
        .max_by_key(|c| c.phone_id)
        .filter(|c| {
            c.phone_id > saved_phone_id
                && c.phone_id as i64 > paired_at
                && now - c.last_seen < RECENT_MICROS
        })
        .cloned()
        .ok_or_else(|| "The paired phone was not found on this Google account.".into())
}
