use super::*;

#[test]
fn the_script_marks_each_reply_as_the_reader_expects() {
    assert!(COMMENT_REPLY.contains(&format!("marker='{}'", crate::git::REPLY_MARKER)));
}

#[test]
fn without_an_id_and_a_text_it_prints_the_usage_and_asks_github_nothing() {
    let usage = crate::usage("comment reply");
    assert_eq!(comment_reply(&[]), Err(usage.clone()));
    assert_eq!(comment_reply(&["PRRT_1".into(), "--resolve".into()]), Err(usage.clone()));
    assert_eq!(comment_reply(&["PRRT_1".into(), "a".into(), "b".into()]), Err(usage));
}
