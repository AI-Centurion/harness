use super::*;

#[test]
fn an_item_keeps_the_issue_it_was_made_from_and_others_have_none() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let linked = add_queue_item(&conn, &p.id, "t", &[], "s", false)
        .unwrap()
        .id;
    let other = add_queue_item(&conn, &p.id, "t", &[], "s", false)
        .unwrap()
        .id;
    set_issue_url(&conn, linked, "https://github.com/o/r/issues/4").unwrap();
    assert_eq!(
        issue_url(&conn, linked).unwrap().as_deref(),
        Some("https://github.com/o/r/issues/4")
    );
    assert_eq!(issue_url(&conn, other).unwrap(), None);
    assert_eq!(issue_url(&conn, 999).unwrap(), None);
}
