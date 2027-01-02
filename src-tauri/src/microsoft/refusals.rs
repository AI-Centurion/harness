//! Microsoft's refusals as sentences for the settings page. Microsoft names each with an `AADSTS` code in its
//! description; the two the user can act on are an organization that wants its administrator to approve Harness, and
//! a personal account, which cannot read Teams chats through Graph.

/// The organization lets only its administrator approve apps, or has not approved Harness yet.
const NEEDS_ADMINISTRATOR: [&str; 4] = ["AADSTS90094", "AADSTS90095", "AADSTS65001", "AADSTS900941"];
/// A personal Microsoft account signed in where only work and school accounts may.
const PERSONAL_ACCOUNT: [&str; 3] = ["AADSTS500200", "AADSTS50020", "AADSTS9002331"];
/// The user said no on Microsoft's page.
const DECLINED: [&str; 1] = ["AADSTS65004"];

pub const ADMINISTRATOR_MESSAGE: &str =
    "Your organization's administrator has to approve Harness first. Ask them to approve it for Microsoft Teams, then sign in again.";
pub const PERSONAL_ACCOUNT_MESSAGE: &str = "Personal Microsoft accounts don't work: Microsoft lets apps read Teams chats only for work and school accounts.";

/// The sentence for a refusal with `error`, Microsoft's `description` and its `subcode`, which says when the user
/// cancelled.
pub fn explain(error: &str, description: &str, subcode: &str) -> String {
    if let Some(message) = known(description) {
        return message.into();
    }
    if subcode == "cancel" || has(description, &DECLINED) {
        return "Microsoft sign-in was cancelled on Microsoft's page.".into();
    }
    // Microsoft's description ends with a trace and a time, of no use to the user.
    let first_line = description.lines().next().unwrap_or_default().trim();
    if first_line.is_empty() { format!("Microsoft did not sign you in: {error}") } else { format!("Microsoft did not sign you in: {first_line}") }
}

/// The sentence for a refusal the user can act on, found by its code in `description`.
pub fn known(description: &str) -> Option<&'static str> {
    if has(description, &NEEDS_ADMINISTRATOR) {
        return Some(ADMINISTRATOR_MESSAGE);
    }
    has(description, &PERSONAL_ACCOUNT).then_some(PERSONAL_ACCOUNT_MESSAGE)
}

fn has(description: &str, codes: &[&str]) -> bool {
    description.split(|c: char| !c.is_ascii_alphanumeric()).any(|word| codes.contains(&word))
}
