use super::*;

#[test]
fn keeps_the_comments_handed_over_per_item_each_once() {
    let conn = open(":memory:").unwrap();
    assert!(handed_over_comments(&conn, 1).unwrap().is_empty());
    hand_over_comments(&conn, 1, &["a".into(), "b".into()]).unwrap();
    hand_over_comments(&conn, 1, &["b".into(), "c".into()]).unwrap();
    hand_over_comments(&conn, 2, &["a".into()]).unwrap();
    let mut first: Vec<String> = handed_over_comments(&conn, 1).unwrap().into_iter().collect();
    first.sort();
    assert_eq!(first, ["a", "b", "c"]);
    assert_eq!(handed_over_comments(&conn, 2).unwrap().len(), 1);
}
