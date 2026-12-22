//! Adding and removing accounts, and their secrets in the Keychain.

use super::*;

#[test]
fn adding_a_claude_account_saves_its_token_under_the_claude_service() {
    let c = db::open(":memory:").unwrap();
    let log = fake_security(0);
    let token = "sk-ant-oat01-0123456789abcdef";
    add(&c, " work ", Kind::Claude, &format!("{token}\n")).unwrap();
    assert_eq!(
        std::fs::read_to_string(&log).unwrap(),
        format!("-i\nadd-generic-password -U -s \"dev.harness.desktop.claude-token\" -a \"work\" -w \"{token}\"\n")
    );
    assert_eq!(
        saved(&c).unwrap(),
        [Saved {
            name: "work".into(),
            kind: Kind::Claude
        }]
    );
    assert_eq!(db::get_setting(&c, KINDS).unwrap().as_deref(), Some("{}"));
}

#[test]
fn adding_a_deepseek_account_saves_its_key_under_the_deepseek_service() {
    let c = db::open(":memory:").unwrap();
    save_names(&c, &["a".into()]).unwrap();
    let log = fake_security(0);
    add(&c, "ds", Kind::DeepSeek, &fake_key()).unwrap();
    assert_eq!(
        std::fs::read_to_string(&log).unwrap(),
        format!("-i\nadd-generic-password -U -s \"dev.harness.desktop.deepseek-key\" -a \"ds\" -w \"{}\"\n", fake_key())
    );
    assert_eq!(
        saved(&c).unwrap(),
        [
            Saved {
                name: "a".into(),
                kind: Kind::Claude
            },
            Saved {
                name: "ds".into(),
                kind: Kind::DeepSeek
            }
        ]
    );
}

#[test]
fn add_refuses_a_bad_name_a_bad_secret_or_a_name_taken_in_any_case_before_the_keychain() {
    let c = db::open(":memory:").unwrap();
    save_names(&c, &["work".into()]).unwrap();
    let log = fake_security(0);
    assert_eq!(
        add(&c, "a b", Kind::DeepSeek, &fake_key()),
        Err("Give the account a name of 1 to 32 letters, digits, \"-\", \"_\" or \".\", with no spaces.".into())
    );
    assert_eq!(
        add(&c, "ds", Kind::DeepSeek, ""),
        Err("Paste the API key.".into())
    );
    assert_eq!(
        add(&c, "WORK", Kind::DeepSeek, &fake_key()),
        Err("There is already an account named WORK.".into())
    );
    assert!(!log.exists());
    assert_eq!(names(&c).unwrap(), ["work"]);
}

#[test]
fn add_saves_nothing_when_the_keychain_refuses_or_cannot_be_run() {
    let c = db::open(":memory:").unwrap();
    fake_security(1);
    assert_eq!(
        add(&c, "ds", Kind::DeepSeek, &fake_key()),
        Err("The Keychain did not save the API key.".into())
    );
    assert_eq!(
        add(&c, "a", Kind::Claude, "sk-ant-oat01-0123456789abcdef"),
        Err("The Keychain did not save the token.".into())
    );
    missing_security();
    let err = add(&c, "ds", Kind::DeepSeek, &fake_key()).unwrap_err();
    assert!(
        err.starts_with("Could not run /nonexistent/security: "),
        "{err}"
    );
    assert_eq!(names(&c).unwrap(), Vec::<String>::new());
    assert_eq!(db::get_setting(&c, KINDS).unwrap(), None);
}

#[test]
fn removing_an_account_deletes_its_secret_and_forgets_its_name_kind_and_pause() {
    let c = with_deepseek();
    set_paused(&c, "a", true).unwrap();
    let log = fake_security(0);
    remove(&c, "ds").unwrap();
    assert_eq!(
        std::fs::read_to_string(&log).unwrap(),
        "delete-generic-password -s dev.harness.desktop.deepseek-key -a ds\n"
    );
    assert_eq!(
        saved(&c).unwrap(),
        [Saved {
            name: "a".into(),
            kind: Kind::Claude
        }]
    );
    assert_eq!(db::get_setting(&c, KINDS).unwrap().as_deref(), Some("{}"));
    assert_eq!(paused(&c).unwrap(), ["a"]);
    remove(&c, "a").unwrap();
    assert_eq!(
        std::fs::read_to_string(&log).unwrap(),
        "delete-generic-password -s dev.harness.desktop.claude-token -a a\n"
    );
    assert_eq!(names(&c).unwrap(), Vec::<String>::new());
    assert_eq!(paused(&c).unwrap(), Vec::<String>::new());
}

#[test]
fn removing_an_account_whose_secret_is_already_gone_still_forgets_it() {
    let c = with_deepseek();
    fake_security(44);
    remove(&c, "ds").unwrap();
    assert_eq!(names(&c).unwrap(), ["a"]);
}

#[test]
fn remove_keeps_the_account_when_the_keychain_refuses_or_cannot_be_run() {
    let c = with_deepseek();
    fake_security(1);
    assert_eq!(
        remove(&c, "ds"),
        Err("The Keychain did not delete the API key.".into())
    );
    assert_eq!(
        remove(&c, "a"),
        Err("The Keychain did not delete the token.".into())
    );
    missing_security();
    let err = remove(&c, "ds").unwrap_err();
    assert!(
        err.starts_with("Could not run /nonexistent/security: "),
        "{err}"
    );
    assert_eq!(
        saved(&c).unwrap(),
        [
            Saved {
                name: "a".into(),
                kind: Kind::Claude
            },
            Saved {
                name: "ds".into(),
                kind: Kind::DeepSeek
            }
        ]
    );
}

#[test]
fn remove_refuses_an_account_a_project_runs_on_and_names_the_projects() {
    let c = with_deepseek();
    let log = fake_security(0);
    let p = db::create_project(&c, "Billing").unwrap();
    db::set_setting(&c, &db::account_key(&p.id), "ds").unwrap();
    assert_eq!(
        remove(&c, "ds"),
        Err("Billing uses this account. Switch it to another account in the project's settings first.".into())
    );
    let q = db::create_project(&c, "Web").unwrap();
    db::set_setting(&c, &db::account_key(&q.id), "ds").unwrap();
    db::archive_project(&c, &q.id).unwrap();
    assert_eq!(
        remove(&c, "ds"),
        Err("Web, Billing use this account. Switch them to another account in the project's settings first.".into())
    );
    assert!(!log.exists());
    assert_eq!(names(&c).unwrap(), ["a", "ds"]);
}
