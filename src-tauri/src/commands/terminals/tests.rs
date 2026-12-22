use std::collections::HashSet;

use super::{is_exit, is_gone};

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
