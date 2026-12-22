//! Saving, reading and deleting the Jira API token.

use super::*;

#[test]
fn the_token_goes_to_the_keychain_on_stdin() {
    let log = fake_security(0);
    save_jira_token("ATATT3x_a-b=C1").unwrap();
    let written = std::fs::read_to_string(log).unwrap();
    assert!(
        written.starts_with("-i\n"),
        "the token must not be an argument: {written}"
    );
    assert!(
        written.contains(&format!(
            "-s \"dev.harness.jira\" -a \"{}\" -w \"ATATT3x_a-b=C1\"",
            crate::identifier()
        )),
        "{written}"
    );
}

#[test]
fn a_token_already_gone_counts_as_deleted() {
    // 44: `security` found no such item.
    fake_security(44);
    assert_eq!(delete_jira_token(), Ok(()));
    assert_eq!(jira_token(), Ok(None));
    fake_security(1);
    assert_eq!(
        delete_jira_token(),
        Err("The Keychain did not delete the Jira API token.".into())
    );
}
