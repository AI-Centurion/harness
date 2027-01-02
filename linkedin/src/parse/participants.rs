//! The people in a conversation and the senders of messages: members, companies and LinkedIn's own senders.

use serde_json::Value;

use super::text_of;
use crate::exchange::Person;

/// The address Harness keeps a participant under, and their name.
pub fn person(participant: &Value) -> Option<Person> {
    let address = participant["hostIdentityUrn"]
        .as_str()
        .filter(|a| !a.is_empty())?
        .to_string();
    let kind = &participant["participantType"];
    let member = &kind["member"];
    let name = if member.is_object() {
        format!(
            "{} {}",
            text_of(&member["firstName"]),
            text_of(&member["lastName"])
        )
        .trim()
        .to_string()
    } else {
        [&kind["organization"]["name"], &kind["custom"]["name"]]
            .into_iter()
            .map(text_of)
            .find(|n| !n.is_empty())
            .unwrap_or_default()
    };
    Some(Person {
        address,
        name: if name.is_empty() {
            "LinkedIn member".into()
        } else {
            name
        },
        placeholder: false,
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn members_companies_and_nameless_senders_each_have_a_name() {
        let member = json!({ "hostIdentityUrn": "urn:li:fsd_profile:M", "participantType": { "member": { "firstName": { "text": "Maria" }, "lastName": { "text": "Smith" } } } });
        let company = json!({ "hostIdentityUrn": "urn:li:fsd_company:1", "participantType": { "organization": { "name": { "text": "Acme" } } } });
        let nameless = json!({ "hostIdentityUrn": "urn:li:x:1", "participantType": {} });
        let names: Vec<String> = [member, company, nameless]
            .iter()
            .filter_map(person)
            .map(|p| p.name)
            .collect();
        assert_eq!(names, ["Maria Smith", "Acme", "LinkedIn member"]);
        assert_eq!(person(&json!({ "participantType": {} })), None);
    }
}
