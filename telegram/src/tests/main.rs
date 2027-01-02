use crate::{api_credentials, unreadable_command_answer};

#[test]
fn the_api_id_must_be_a_number_and_the_hash_given() {
    let given = |id: &str, hash: &str| api_credentials(Some(id.into()), Some(hash.into())).map(|c| (c.id, c.hash));
    assert_eq!(given(" 12345 ", "abc123\n"), Some((12345, "abc123".into())));
    assert_eq!(given("twelve", "abc123"), None);
    assert_eq!(given("12345", " "), None);
    assert!(api_credentials(None, Some("abc123".into())).is_none());
    assert!(api_credentials(Some("12345".into()), None).is_none());
}

#[test]
fn an_unreadable_command_is_answered_when_it_has_a_request_number() {
    let Err(error) = serde_json::from_str::<crate::protocol::Command>("{") else { panic!("an unfinished line was read") };
    assert_eq!(unreadable_command_answer(r#"{"request":4,"type":5}"#, &error).unwrap().request, 4);
    assert!(unreadable_command_answer("{", &error).is_none());
}
