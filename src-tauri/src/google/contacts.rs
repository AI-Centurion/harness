//! Saving the name of a phone number in the user's Google contacts.

use serde_json::{json, Value};

use super::api::Google;

const PEOPLE: &str = "https://people.googleapis.com/v1";

/// Renames the contact with `number`, or adds one. A phone that syncs the account's contacts then shows the name.
pub fn save_name(google: &Google, number: &str, name: &str) -> Result<(), String> {
    let names = json!([{ "unstructuredName": name }]);
    match find(google, number)? {
        Some(person) => {
            let id = person["resourceName"].as_str().ok_or("Google's answer could not be read.")?;
            let url = format!("{PEOPLE}/{id}:updateContact?updatePersonFields=names");
            google.change("PATCH", &url, json!({ "etag": person["etag"], "metadata": person["metadata"], "names": names }))?;
        }
        None => {
            google.change("POST", &format!("{PEOPLE}/people:createContact"), json!({ "names": names, "phoneNumbers": [{ "value": number }] }))?;
        }
    }
    Ok(())
}

/// The first contact with `number`. All contacts are read, as Google's search finds a number only as it was typed.
fn find(google: &Google, number: &str) -> Result<Option<Value>, String> {
    let mut page = String::new();
    loop {
        let query = [("personFields", "names,phoneNumbers,metadata"), ("pageSize", "1000"), ("pageToken", page.as_str())];
        let answer = google.get(&format!("{PEOPLE}/people/me/connections"), &query)?;
        let people = answer["connections"].as_array().map(Vec::as_slice).unwrap_or_default();
        if let Some(person) = people.iter().find(|p| has_number(p, number)) {
            return Ok(Some(person.clone()));
        }
        match answer["nextPageToken"].as_str() {
            Some(next) => page = next.into(),
            None => return Ok(None),
        }
    }
}

/// Google gives a number in international form, `canonicalForm`, when it knows its country.
fn has_number(person: &Value, number: &str) -> bool {
    let numbers = person["phoneNumbers"].as_array().map(Vec::as_slice).unwrap_or_default();
    numbers.iter().flat_map(|n| [&n["canonicalForm"], &n["value"]]).filter_map(Value::as_str).any(|n| digits(n) == digits(number))
}

fn digits(number: &str) -> String {
    number.chars().filter(char::is_ascii_digit).collect()
}
