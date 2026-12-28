//! Which agents get the help of `harness-command`.

use super::*;

#[test]
fn an_agent_on_the_mac_gets_what_the_help_command_prints() {
    assert!(command_help().contains(harness_core::help(false).trim_end()));
}

#[test]
fn a_worker_on_github_gets_the_runners_help() {
    let help = command_help_on_github();
    assert!(help.contains("You are on a GitHub Actions runner.") && !help.contains("queue add"), "{help}");
}

#[test]
fn a_conversation_without_bash_gets_no_help() {
    let c = db::open(Path::new(":memory:")).unwrap();
    personas::sync(&c).unwrap();
    let help = |name: &str| conversation_command_help(&c, Some(name)).unwrap();
    assert_eq!(help("chat"), command_help());
    assert_eq!(help("no such persona"), command_help());
    assert_eq!(help(personas::ISSUE_REPORTER), "");
}
