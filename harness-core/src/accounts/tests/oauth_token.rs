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
    let answer = |secret: &str| std::fs::write(&script, format!("#!/bin/sh\necho {secret}\n")).unwrap();
    answer("sk-ant-oat01-0123456789");
    assert_eq!(oauth_token(&account(Kind::Claude)).as_deref(), Some("sk-ant-oat01-0123456789"));
    assert_eq!(oauth_token(&account(Kind::DeepSeek)), None);
    answer("sk-ant-api03-0123456789");
    assert_eq!(oauth_token(&account(Kind::Claude)), None);
    fake_security(44);
    assert_eq!(oauth_token(&account(Kind::Claude)), None);
}
