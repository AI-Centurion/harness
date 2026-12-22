//! Saving and reading the backup key.

use super::*;

#[test]
fn the_backup_key_goes_to_the_keychain_on_stdin() {
    let log = fake_security(0);
    save_backup_key("abc-DEF_123").unwrap();
    let written = std::fs::read_to_string(log).unwrap();
    assert!(
        written.starts_with("-i\n"),
        "the key must not be an argument: {written}"
    );
    assert!(
        written.contains(&format!(
            "-s \"dev.harness.backup\" -a \"{}\" -w \"abc-DEF_123\"",
            crate::identifier()
        )),
        "{written}"
    );
}

#[test]
fn a_key_the_keychain_line_cannot_quote_is_refused() {
    fake_security(0);
    assert!(save_backup_key("a\"b").is_err());
    assert!(save_backup_key("").is_err());
}

#[test]
fn a_failed_save_is_an_error() {
    fake_security(1);
    assert_eq!(
        save_backup_key("abc"),
        Err("The Keychain did not save the backup key.".into())
    );
}

#[test]
fn no_saved_key_reads_as_none() {
    // 44: `security` found no such item.
    fake_security(44);
    assert_eq!(backup_key(), Ok(None));
    fake_security(1);
    assert!(backup_key().is_err());
}
