use std::collections::HashSet;

use super::{account_kind, is_exit, is_gone};
use crate::{accounts, db, Db};

#[test]
fn only_a_bare_exit_ends_the_agent() {
    assert!(is_exit("exit"));
    assert!(is_exit(" exit\n"));
    assert!(!is_exit("exit now"));
    assert!(!is_exit("Exit"));
    assert!(!is_exit(""));
}

#[test]
fn a_pane_is_gone_only_when_tmux_says_so() {
    let live = HashSet::from(["%1".to_string()]);
    assert!(is_gone(Some(&live), "%2"));
    assert!(!is_gone(Some(&live), "%1"));
    assert!(!is_gone(None, "%2"), "tmux could not be asked");
}

#[test]
fn an_agent_whose_pane_is_gone_counts_as_claude_and_a_saved_account_has_its_kind() {
    let conn = db::open(":memory:").unwrap();
    db::set_setting(&conn, "claude_account_kinds", r#"{"work":"deepseek"}"#).unwrap();
    let db = Db::new(conn);
    assert_eq!(account_kind(&db, None), Ok(accounts::Kind::Claude));
    assert_eq!(account_kind(&db, Some("work".into())), Ok(accounts::Kind::DeepSeek));
    assert_eq!(account_kind(&db, Some("@main".into())), Ok(accounts::Kind::Claude));
}
