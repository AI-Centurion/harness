//! Which secrets count as a token from `claude setup-token`.

use super::*;

#[test]
fn only_a_setup_token_is_taken() {
    assert_eq!(check_oauth_token(" sk-ant-oat01-0123456789 \n"), Ok("sk-ant-oat01-0123456789"));
    let api_key = "sk-ant-api03-0123456789";
    assert!(!check_oauth_token(api_key).unwrap_err().contains(api_key));
}

#[test]
fn an_account_offers_its_token_only_when_the_keychain_holds_one_for_claude() {
    let account = |kind| Saved { name: "work".into(), kind };
    let log = fake_security(0);
    let script = log.with_file_name("security");
    let answer = |secret: &str| {
        std::fs::write(&script, format!("#!/bin/sh\necho {secret}\n")).unwrap();
        wait_until_runnable(&script);
    };
    answer("sk-ant-oat01-0123456789");
    assert_eq!(oauth_token(&account(Kind::Claude)).as_deref(), Some("sk-ant-oat01-0123456789"));
    assert_eq!(oauth_token(&account(Kind::DeepSeek)), None);
    answer("sk-ant-api03-0123456789");
    assert_eq!(oauth_token(&account(Kind::Claude)), None);
    fake_security(44);
    assert_eq!(oauth_token(&account(Kind::Claude)), None);
}

#[test]
fn a_project_uses_its_own_account_and_on_automatic_each_unpaused_one() {
    let c = db::open(":memory:").unwrap();
    db::create_project(&c, "p").unwrap();
    save_names(&c, &["a".into(), "b".into(), "d".into()]).unwrap();
    set_paused(&c, "a", true).unwrap();
    let mut project = db::list_projects(&c, false).unwrap().remove(0);
    let mut used = |automatic, account: Option<&str>| {
        (project.automatic, project.account) = (automatic, account.map(String::from));
        project_accounts(&c, &project).unwrap().into_iter().map(|a| a.name).collect::<Vec<_>>()
    };
    assert_eq!(used(false, Some("b")), ["b"]);
    assert_eq!(used(false, Some("a")), ["a"]);
    assert_eq!(used(false, None), [MAIN]);
    assert_eq!(used(true, Some("b")), [MAIN, "b", "d"]);
}

#[test]
fn the_main_token_is_saved_outside_the_list_of_added_accounts() {
    let log = fake_security(0);
    let token = "sk-ant-oat01-0123456789abcdef";
    save_main_token(&format!(" {token}\n")).unwrap();
    assert_eq!(
        std::fs::read_to_string(&log).unwrap(),
        format!("-i\nadd-generic-password -U -s \"dev.harness.desktop.claude-token\" -a \"@main\" -w \"{token}\"\n")
    );
    fake_security(1);
    assert_eq!(save_main_token(token), Err("The Keychain did not save the token.".into()));
}

#[test]
fn an_api_key_is_refused_as_the_main_token_before_the_keychain() {
    let log = fake_security(0);
    assert_eq!(save_main_token("sk-ant-api03-0123456789"), Err("That is not a token `claude setup-token` prints.".into()));
    assert!(!log.exists());
}

#[test]
fn a_missing_main_token_differs_from_a_keychain_that_does_not_answer() {
    let log = fake_security(0);
    assert_eq!(main_token_saved(), Ok(true));
    // Without `-w`, `security` does not read the secret.
    assert_eq!(std::fs::read_to_string(&log).unwrap(), "find-generic-password -s dev.harness.desktop.claude-token -a @main\n");
    fake_security(44);
    assert_eq!(main_token_saved(), Ok(false));
    fake_security(1);
    assert_eq!(main_token_saved(), Err("The Keychain did not say whether it holds the token.".into()));
    missing_security();
    assert!(main_token_saved().unwrap_err().starts_with("Could not run /nonexistent/security: "));
}
