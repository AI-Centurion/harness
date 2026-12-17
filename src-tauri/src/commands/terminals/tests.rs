use super::is_exit;

#[test]
fn only_a_bare_exit_ends_the_agent() {
    assert!(is_exit("exit"));
    assert!(is_exit(" exit\n"));
    assert!(!is_exit("exit now"));
    assert!(!is_exit("Exit"));
    assert!(!is_exit(""));
}
