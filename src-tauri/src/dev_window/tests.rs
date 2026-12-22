use super::*;

#[test]
fn a_window_that_starts_minimized_is_created_hidden_and_without_focus() {
    let mut windows = [WindowConfig::default()];
    assert!(windows[0].visible && windows[0].focus);
    hide(&mut windows);
    assert!(!windows[0].visible && !windows[0].focus);
}
