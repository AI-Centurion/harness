use super::*;

#[test]
fn only_launcher_arguments_open_the_window() {
    let launch = |a: &[&str]| launch(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    assert_eq!(launch(&[]), Launch::Open);
    assert_eq!(launch(&["-psn_0_123"]), Launch::Open);
    assert_eq!(launch(&["--help"]), Launch::Help);
    assert_eq!(launch(&["-h"]), Launch::Help);
    for a in [
        &["queue"][..],
        &["queue", "list"],
        &["bogus"],
        &["statusline"],
    ] {
        assert_eq!(launch(a), Launch::Unknown);
    }
}
