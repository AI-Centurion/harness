//! LinkedIn's answers read into what Harness keeps, with no network: tests check it against made-up answers. The field
//! names are those LinkedIn's messaging page reads; anything missing is skipped rather than failing the whole answer.

pub mod content;
pub mod conversations;
pub mod messages;
pub mod participants;
pub mod profile;
pub mod sponsored;

use serde_json::Value;

/// The list in a GraphQL answer: `data` holds one query result, under a name that depends on the query, with its
/// `elements`.
pub fn elements(answer: &Value) -> &[Value] {
    let mut results = answer["data"]
        .as_object()
        .into_iter()
        .flat_map(|data| data.values());
    results
        .find_map(|result| result["elements"].as_array())
        .map_or(&[], Vec::as_slice)
}

/// A text field, which LinkedIn gives either as a string or as {"text": ...}.
pub fn text_of(value: &Value) -> String {
    value
        .as_str()
        .or_else(|| value["text"].as_str())
        .unwrap_or_default()
        .trim()
        .to_string()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn the_elements_are_found_under_any_query_name() {
        let answer = json!({ "data": { "messengerMessagesBySyncToken": { "elements": [1, 2] } } });
        assert_eq!(elements(&answer), &[json!(1), json!(2)]);
        assert!(elements(&json!({ "errors": [] })).is_empty());
        assert_eq!(
            (
                text_of(&json!({ "text": " Maria " })),
                text_of(&json!("Smith")),
                text_of(&json!(null))
            ),
            ("Maria".into(), "Smith".into(), String::new())
        );
    }
}
