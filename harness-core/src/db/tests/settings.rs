use super::*;

#[test]
fn a_deleted_setting_reads_as_never_set() {
    let conn = open(":memory:").unwrap();
    set_setting(&conn, "jira_account", "{}").unwrap();
    set_setting(&conn, "other", "kept").unwrap();
    delete_setting(&conn, "jira_account").unwrap();
    assert_eq!(get_setting(&conn, "jira_account").unwrap(), None);
    assert_eq!(get_setting(&conn, "other").unwrap().as_deref(), Some("kept"));
}
