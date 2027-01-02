use super::*;

#[test]
fn the_api_id_is_a_number_and_the_api_hash_32_hexadecimal_digits_or_left_out() {
    let hash = "0123456789abcdef0123456789abcdef";
    assert_eq!(check_api_credentials("123456", hash), Ok(()));
    assert_eq!(check_api_credentials("123456", ""), Ok(()));
    assert!(check_api_credentials("", hash).is_err());
    assert!(check_api_credentials("12a", hash).is_err());
    assert!(check_api_credentials("123456", "not a hash").is_err());
    assert!(check_api_credentials("123456", &format!("{hash}0")).is_err());
}

#[test]
fn the_helper_starts_only_with_both_credentials() {
    let environment = environment_of(Some("123456".into()), Some("made-up hash".into())).unwrap();
    assert_eq!(environment, [("TELEGRAM_API_ID", "123456".to_string()), ("TELEGRAM_API_HASH", "made-up hash".to_string())]);
    assert_eq!(environment_of(Some("123456".into()), None), Err(NO_API_CREDENTIALS.into()));
    assert_eq!(environment_of(None, Some("made-up hash".into())), Err(NO_API_CREDENTIALS.into()));
}

#[test]
fn an_empty_password_is_not_given_to_the_helper() {
    assert_eq!(submit_password(&Helper::new(&TELEGRAM), ""), Err("Type the password first.".into()));
    assert_eq!(submit_password(&Helper::new(&TELEGRAM), "right horse"), Err("Telegram is not connected.".into()));
}
