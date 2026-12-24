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
    assert!(used(false, None).is_empty());
    assert_eq!(used(true, Some("b")), ["b", "d"]);
}
