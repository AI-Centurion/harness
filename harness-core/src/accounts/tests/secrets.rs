//! Reading a secret, and checking names and secrets before the Keychain.

use super::*;

#[test]
fn the_main_login_is_read_from_no_keychain() {
    let db = std::sync::Mutex::new(db::open(":memory:").unwrap());
    assert_eq!(login(&db, MAIN).unwrap(), Login::main());
}

#[test]
fn a_missing_secret_names_the_accounts_provider() {
    let db = std::sync::Mutex::new(with_deepseek());
    let name = "gone".to_string();
    save_names(&db.lock().unwrap(), std::slice::from_ref(&name)).unwrap();
    // 44: `security` found no such item.
    fake_security(44);
    let err = login(&db, &name).unwrap_err();
    assert!(
        err.starts_with(&format!(
            "The token of the Claude account {name} is not in the Keychain"
        )),
        "{err}"
    );
    set_kind(&db.lock().unwrap(), &name, Some(Kind::DeepSeek)).unwrap();
    let err = login(&db, &name).unwrap_err();
    assert!(
        err.starts_with(&format!(
            "The API key of the DeepSeek account {name} is not in the Keychain"
        )),
        "{err}"
    );
}

#[test]
fn a_claude_token_and_a_deepseek_key_each_get_their_own_check() {
    let token = "sk-ant-oat01-abc~+/=.0123456789";
    assert_eq!(
        validate_secret(Kind::Claude, &format!("  {token}\n")),
        Ok(token)
    );
    assert_eq!(
        validate_secret(Kind::Claude, " "),
        Err("Paste the token.".into())
    );
    let not_token = "That does not look like a Claude token. Copy the whole token `claude setup-token` prints, and nothing else.";
    assert_eq!(
        validate_secret(Kind::Claude, "short"),
        Err(not_token.into())
    );
    assert_eq!(
        validate_secret(Kind::Claude, &"a".repeat(501)),
        Err(not_token.into())
    );
    assert_eq!(
        validate_secret(Kind::Claude, &"a".repeat(500)).map(str::len),
        Ok(500)
    );
    let key = fake_key();
    assert_eq!(validate_secret(Kind::DeepSeek, &key), Ok(key.as_str()));
    assert_eq!(
        validate_secret(Kind::DeepSeek, ""),
        Err("Paste the API key.".into())
    );
    let not_key = "That does not look like a DeepSeek API key. Copy the whole API key DeepSeek's platform shows when you create it, and nothing else.";
    // A Claude token's other characters are not in a DeepSeek key, and its length limit is lower.
    assert_eq!(validate_secret(Kind::DeepSeek, token), Err(not_key.into()));
    assert_eq!(
        validate_secret(Kind::DeepSeek, &"a".repeat(201)),
        Err(not_key.into())
    );
    assert_eq!(
        validate_secret(Kind::DeepSeek, "sk-short"),
        Err(not_key.into())
    );
}

#[test]
fn add_checks_the_name_and_secret_before_the_keychain() {
    let c = db::open(":memory:").unwrap();
    assert_eq!(add(&c, "ds", Kind::DeepSeek, "not a key"), Err("That does not look like a DeepSeek API key. Copy the whole API key DeepSeek's platform shows when you create it, and nothing else.".into()));
    save_names(&c, &["DS".into()]).unwrap();
    assert_eq!(
        add(&c, "ds", Kind::DeepSeek, &fake_key()),
        Err("There is already an account named ds.".into())
    );
    assert_eq!(
        saved(&c).unwrap(),
        [Saved {
            name: "DS".into(),
            kind: Kind::Claude
        }]
    );
}
