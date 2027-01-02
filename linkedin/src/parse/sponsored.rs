//! Sponsored messages: advertisers' InMail, which LinkedIn puts in the inbox. They never reach Harness, so they cannot
//! open a tab. Not checked against LinkedIn yet: these are the marks its page shows them by.

use serde_json::Value;

/// A conversation LinkedIn files as sponsored, or that carries an advertiser's details.
pub fn is_sponsored_conversation(conversation: &Value) -> bool {
    let filed_as_sponsored = conversation["categories"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .any(|c| c.to_ascii_uppercase().contains("SPONSORED"));
    filed_as_sponsored || has_sponsored_field(conversation)
}

/// A message whose content is an advertiser's.
pub fn is_sponsored_message(message: &Value) -> bool {
    let format = message["messageBodyRenderFormat"]
        .as_str()
        .unwrap_or_default();
    format.eq_ignore_ascii_case("SPONSORED")
        || has_sponsored_field(message)
        || message["renderContent"]
            .as_array()
            .into_iter()
            .flatten()
            .any(has_sponsored_field)
}

/// Whether any field whose name says "sponsored" holds something.
fn has_sponsored_field(value: &Value) -> bool {
    value.as_object().is_some_and(|fields| {
        fields.iter().any(|(name, value)| {
            name.to_ascii_lowercase().contains("sponsored") && !value.is_null() && value != false
        })
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn sponsored_conversations_and_messages_are_known_by_their_category_or_fields() {
        assert!(is_sponsored_conversation(
            &json!({ "categories": ["INBOX", "SPONSORED_INBOX"] })
        ));
        assert!(is_sponsored_conversation(
            &json!({ "categories": ["INBOX"], "sponsoredConversationMetadata": { "advertiser": "Acme" } })
        ));
        assert!(!is_sponsored_conversation(
            &json!({ "categories": ["INBOX", "PRIMARY_INBOX"], "sponsoredConversationMetadata": null })
        ));
        assert!(is_sponsored_message(
            &json!({ "messageBodyRenderFormat": "SPONSORED" })
        ));
        assert!(is_sponsored_message(
            &json!({ "renderContent": [{ "sponsoredMessageContent": {} }] })
        ));
        assert!(!is_sponsored_message(
            &json!({ "messageBodyRenderFormat": "DEFAULT", "isSponsored": false })
        ));
    }
}
