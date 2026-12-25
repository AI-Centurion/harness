use super::*;

#[test]
fn only_launcher_arguments_open_the_window() {
    let launch = |a: &[&str]| launch(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    assert_eq!(launch(&[]), Launch::Open);
    assert_eq!(launch(&["-psn_0_123"]), Launch::Open);
    assert_eq!(launch(&["--help"]), Launch::Help);
    assert_eq!(launch(&["-h"]), Launch::Help);
    for a in [&["queue"][..], &["queue", "list"], &["bogus"], &["statusline"]] {
        assert_eq!(launch(a), Launch::Unknown);
    }
}

#[test]
fn help_goes_to_standard_output_and_unknown_arguments_to_standard_error_with_code_2() {
    let help = harness_core::help(true);
    let answer = |launch| {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = answer_launch(launch, &mut out, &mut err);
        (code, String::from_utf8(out).unwrap(), String::from_utf8(err).unwrap())
    };
    assert_eq!(answer(Launch::Open), (None, String::new(), String::new()));
    assert_eq!(answer(Launch::Help), (Some(0), help.clone(), String::new()));
    assert_eq!(answer(Launch::Unknown), (Some(2), String::new(), help));
}
