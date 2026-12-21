use super::*;
use crate::agent::session::{parse_elapsed, youngest_login};

#[test]
fn reads_each_form_of_elapsed_time() {
    assert_eq!(parse_elapsed("   05:07\n"), Some(307));
    assert_eq!(parse_elapsed("02:05:07"), Some(7507));
    assert_eq!(parse_elapsed("3-02:05:07"), Some(3 * 86_400 + 7507));
}

#[test]
fn rejects_what_is_not_an_elapsed_time() {
    for text in ["", "07", "1:2:3:4", "x-02:05", "02:aa"] {
        assert_eq!(parse_elapsed(text), None, "{text:?}");
    }
}

#[test]
fn the_login_is_the_users_youngest_loginwindow() {
    let ps = "  501  3-01:00:00 /System/Library/CoreServices/loginwindow.app/Contents/MacOS/loginwindow\n\
                0     2:00:00 /System/Library/CoreServices/loginwindow.app/Contents/MacOS/loginwindow\n\
              501       34:16 /System/Library/CoreServices/loginwindow.app/Contents/MacOS/loginwindow\n\
              501       00:05 /usr/bin/notloginwindow\n";
    assert_eq!(youngest_login(ps, 501), Some(34 * 60 + 16));
    assert_eq!(youngest_login(ps, 502), None);
}

#[test]
fn an_agent_that_is_not_running_is_not_stranded() {
    assert!(!stranded("json:no-such-agent", 0));
}
