use std::collections::HashMap;

use serde_json::json;

use super::super::emoji::resolve;

#[test]
fn an_alias_of_a_custom_emoji_takes_its_address_and_any_other_alias_is_left_for_the_standard_emoji()
{
    let v = json!({ "ok": true, "emoji": {
        "reindeer-harness": "https://emoji.slack-edge.com/T1/reindeer-harness/a.png",
        "rh": "alias:reindeer-harness",
        "thumbs": "alias:+1",
        "loop": "alias:rh",
    } });
    let want: HashMap<String, String> = [
        (
            "reindeer-harness",
            "https://emoji.slack-edge.com/T1/reindeer-harness/a.png",
        ),
        (
            "rh",
            "https://emoji.slack-edge.com/T1/reindeer-harness/a.png",
        ),
        ("thumbs", "alias:+1"),
    ]
    .map(|(k, v)| (k.to_string(), v.to_string()))
    .into();
    assert_eq!(resolve(&v), want);
    assert!(resolve(&json!({ "ok": true })).is_empty());
}
