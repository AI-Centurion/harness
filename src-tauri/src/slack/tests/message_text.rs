use serde_json::json;

use super::super::message_text::of;

#[test]
fn the_text_stands_alone_when_there_is_one() {
    assert_eq!(of(&json!({ "text": "hi", "blocks": [{ "type": "header", "text": { "type": "plain_text", "text": "other" } }] })), "hi");
}

#[test]
fn blocks_are_read_when_the_text_is_empty() {
    let m = json!({ "text": "", "blocks": [
        { "type": "header", "text": { "type": "plain_text", "text": "CPU > 90%" } },
        { "type": "divider" },
        { "type": "section", "text": { "type": "mrkdwn", "text": "<https://x.io|web-1>" }, "fields": [{ "type": "mrkdwn", "text": "prod" }] },
        { "type": "context", "elements": [{ "type": "image", "alt_text": "logo" }, { "type": "mrkdwn", "text": "just now" }] },
        { "type": "actions", "elements": [{ "type": "button", "text": { "type": "plain_text", "text": "Mute" } }] },
    ] });
    assert_eq!(of(&m), "CPU &gt; 90%\n<https://x.io|web-1>\nprod\njust now");
}

#[test]
fn rich_text_becomes_slacks_markup() {
    let m = json!({ "blocks": [{ "type": "rich_text", "elements": [
        { "type": "rich_text_section", "elements": [
            { "type": "user", "user_id": "U1" }, { "type": "text", "text": " a & b " }, { "type": "link", "url": "https://x.io", "text": "log" },
            { "type": "link", "url": "https://y.io" }, { "type": "emoji", "name": "fire" }, { "type": "channel", "channel_id": "C1" },
            { "type": "usergroup", "usergroup_id": "S1" }, { "type": "broadcast", "range": "here" },
        ] },
        { "type": "rich_text_list", "elements": [
            { "type": "rich_text_section", "elements": [{ "type": "text", "text": "one" }] },
            { "type": "rich_text_section", "elements": [{ "type": "text", "text": "two" }] },
        ] },
    ] }] });
    assert_eq!(of(&m), "<@U1> a &amp; b <https://x.io|log><https://y.io>:fire:<#C1><!subteam^S1><!here>\n• one\n• two");
}

#[test]
fn attachments_are_read_with_their_summary_only_when_they_show_nothing_else() {
    let m = json!({ "text": " ", "attachments": [
        { "title": "Alert", "text": "disk full", "fields": [{ "title": "Host", "value": "web-1" }], "fallback": "summary" },
        { "blocks": [{ "type": "section", "text": { "type": "mrkdwn", "text": "in a block" } }], "fallback": "summary" },
        { "fallback": "only a summary" },
        { "from_url": "https://x.io", "title": "a link preview" },
        { "is_share": true, "text": "a forwarded message" },
    ] });
    assert_eq!(of(&m), "Alert\ndisk full\nHost\nweb-1\nin a block\nonly a summary");
}
