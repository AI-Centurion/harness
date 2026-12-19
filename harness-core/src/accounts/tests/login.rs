//! The environment each kind of login gives a session.

use super::*;

#[test]
fn a_cloud_session_takes_the_main_login_for_a_deepseek_choice() {
    let c = with_deepseek();
    assert_eq!(pick_claude(&c, Some("ds")).unwrap(), MAIN);
    assert_eq!(pick_claude(&c, Some("a")).unwrap(), "a");
    assert_eq!(pick_claude(&c, None).unwrap(), MAIN);
    assert_eq!(pick_claude(&c, Some(AUTO)).unwrap(), MAIN);
}

#[test]
fn the_main_login_unsets_the_claude_token_and_every_deepseek_variable() {
    let want: Env = std::iter::once(("CLAUDE_CODE_OAUTH_TOKEN", None))
        .chain(DEEPSEEK_UNSET.map(|v| (v, None)))
        .collect();
    assert_eq!(
        Login::main(),
        Login {
            account: MAIN.into(),
            kind: Kind::Claude,
            env: want
        }
    );
}

#[test]
fn a_claude_account_sets_its_token_and_unsets_every_deepseek_variable() {
    let want: Env = std::iter::once(("CLAUDE_CODE_OAUTH_TOKEN", Some("tok".to_string())))
        .chain(DEEPSEEK_UNSET.map(|v| (v, None)))
        .collect();
    assert_eq!(Login::new("a", Kind::Claude, Some("tok")).env, want);
}

#[test]
fn a_deepseek_account_points_claude_code_at_deepseek_with_its_key_and_models() {
    let some = |v: &str| Some(v.to_string());
    let want: Env = vec![
        (
            "ANTHROPIC_BASE_URL",
            some("https://api.deepseek.com/anthropic"),
        ),
        ("ANTHROPIC_AUTH_TOKEN", some("key")),
        ("ANTHROPIC_DEFAULT_FABLE_MODEL", some("deepseek-v4-pro")),
        ("ANTHROPIC_DEFAULT_OPUS_MODEL", some("deepseek-v4-pro")),
        ("ANTHROPIC_DEFAULT_SONNET_MODEL", some("deepseek-flash")),
        ("ANTHROPIC_DEFAULT_HAIKU_MODEL", some("deepseek-flash")),
        ("CLAUDE_CODE_SUBAGENT_MODEL", some("deepseek-flash")),
        ("HARNESS_ACCOUNT_KIND", some("deepseek")),
        ("CLAUDE_CODE_OAUTH_TOKEN", None),
        ("ANTHROPIC_API_KEY", None),
        ("ANTHROPIC_MODEL", None),
    ];
    assert_eq!(Login::new("ds", Kind::DeepSeek, Some("key")).env, want);
}

#[test]
fn apply_sets_and_removes_the_logins_variables_on_a_command() {
    let mut cmd = Command::new("true");
    Login::new("a", Kind::Claude, Some("tok")).apply(&mut cmd);
    let envs: HashMap<_, _> = cmd
        .get_envs()
        .map(|(k, v)| {
            (
                k.to_string_lossy().into_owned(),
                v.map(|v| v.to_string_lossy().into_owned()),
            )
        })
        .collect();
    assert_eq!(envs["CLAUDE_CODE_OAUTH_TOKEN"].as_deref(), Some("tok"));
    assert_eq!(envs["ANTHROPIC_BASE_URL"], None);
    assert_eq!(envs.len(), 9);
}

#[test]
fn a_claude_login_through_the_proxy_sends_its_requests_to_the_proxy() {
    let login = Login::new("a", Kind::Claude, Some("tok"))
        .through_proxy(|| Some("http://127.0.0.1:1".into()));
    let base = login
        .env
        .iter()
        .find(|(name, _)| *name == "ANTHROPIC_BASE_URL")
        .unwrap();
    assert_eq!(base.1.as_deref(), Some("http://127.0.0.1:1"));
}

#[test]
fn a_claude_login_goes_straight_to_the_api_when_the_proxy_cannot_run() {
    assert_eq!(Login::main().through_proxy(|| None), Login::main());
}

#[test]
fn a_deepseek_login_never_goes_through_the_proxy() {
    let deepseek = Login::new("ds", Kind::DeepSeek, Some("key"));
    assert_eq!(
        deepseek
            .clone()
            .through_proxy(|| panic!("asked for the proxy")),
        deepseek
    );
}

#[test]
fn with_trimming_off_a_session_logs_in_straight_to_the_api() {
    let db = std::sync::Mutex::new(db::open(":memory:").unwrap());
    crate::proxy::set_enabled(&db.lock().unwrap(), false).unwrap();
    assert_eq!(login(&db, MAIN).unwrap(), Login::main());
}
