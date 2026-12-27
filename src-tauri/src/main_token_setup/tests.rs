//! Reading the token `claude setup-token` prints, with made-up tokens.

use std::sync::mpsc::{channel, Receiver};
use std::time::Duration;

use super::*;

const TOKEN: &str = "sk-ant-oat01-made_up-Token-0123456789abcdefghijklmnop";

/// `sh -c script`, run in the temp folder, as a stand-in for `claude setup-token`.
fn sh(script: &str) -> CommandBuilder {
    let mut cmd = CommandBuilder::new("/bin/sh");
    cmd.args(["-c", script]);
    cmd.cwd(std::env::temp_dir());
    cmd
}

/// Starts `script` and returns what the page is told, and what was saved.
fn run(terms: &Terminals, script: &str) -> (Receiver<Progress>, Receiver<String>) {
    let (progress, page) = channel();
    let (saved, keychain) = channel();
    let save = move |token: &str| {
        saved.send(token.to_string()).unwrap();
        Ok(())
    };
    start(terms, "r1", sh(script), save, move |p| drop(progress.send(p))).unwrap();
    (page, keychain)
}

/// Everything the page is told, up to the end, which must come within 5 seconds.
fn until_end(page: &Receiver<Progress>) -> Vec<Progress> {
    let mut told = Vec::new();
    loop {
        let p = page.recv_timeout(Duration::from_secs(5)).expect("the end");
        let end = !matches!(p, Progress::Waiting { .. });
        told.push(p);
        if end {
            return told;
        }
    }
}

#[test]
fn the_screen_text_has_no_escape_codes() {
    let printed = b"\x1b[?25l\x1b[2K\x1b[1A\x1b[38;5;220mtoken\x1b[0m\x1b[2Cnext\x1b]8;;https://a.example\x1b\\link\x1b]8;;\x07\x1b(B\r\nend";
    assert_eq!(screen_text(printed), "token nextlink\nend");
}

#[test]
fn other_escapes_lose_only_the_character_after_them() {
    assert_eq!(screen_text(b"a\x1b7b\x1b8c"), "abc");
}

#[test]
fn the_output_keeps_only_its_last_part_and_tells_only_changes() {
    let mut output = Output { bytes: Vec::new(), told: Progress::Waiting { sign_in_link: None, code_asked: false } };
    assert_eq!(output.add(vec![b'x'; KEPT_OUTPUT]), None);
    let asked = output.add(b"Paste code".to_vec());
    assert_eq!(asked, Some(Progress::Waiting { sign_in_link: None, code_asked: true }));
    assert_eq!(output.bytes.len(), KEPT_OUTPUT);
    assert!(output.bytes.ends_with(b"xPaste code"));
    assert_eq!(output.add(b" ".to_vec()), None);
}

#[test]
fn the_token_is_found_whole_and_the_last_one_wins() {
    let text = format!("Your token:\n\n{TOKEN}\n\nStore this token securely.");
    assert_eq!(find_token(&text), Some(TOKEN));
    assert_eq!(find_token(&format!("sk-ant-oat01-old\n{TOKEN}")), Some(TOKEN));
    assert_eq!(find_token("export CLAUDE_CODE_OAUTH_TOKEN=<token>"), None);
}

#[test]
fn waiting_passes_on_the_sign_in_link_and_whether_a_code_is_asked() {
    assert_eq!(waiting("Opening browser to sign in…"), Progress::Waiting { sign_in_link: None, code_asked: false });
    let text = "Browser didn't open? Use the url below to sign in:\n\nhttps://claude.ai/oauth/authorize?code=true&state=x\n\nPaste code here if prompted >";
    let link = Some("https://claude.ai/oauth/authorize?code=true&state=x".to_string());
    assert_eq!(waiting(text), Progress::Waiting { sign_in_link: link, code_asked: true });
}

#[test]
fn an_exit_without_a_token_says_what_it_printed_last_but_never_part_of_a_token() {
    let saved = |_: &str| -> Result<(), String> { panic!("nothing to save") };
    let reason = |p| match p {
        Progress::Failed { reason } => reason,
        other => panic!("{other:?}"),
    };
    assert_eq!(reason(finish("", saved)), "`claude setup-token` ended without printing a token.");
    assert_eq!(reason(finish("Opening…\nOAuth error: timed out\n\n", saved)), "`claude setup-token` ended without printing a token. It said: OAuth error: timed out");
    assert_eq!(reason(finish("partial sk-ant-", saved)), "`claude setup-token` ended without printing a token.");
}

#[test]
fn a_token_the_keychain_refuses_fails_with_its_reason() {
    let refused = finish(TOKEN, |_| Err("The Keychain is locked.".into()));
    assert_eq!(refused, Progress::Failed { reason: "The Keychain is locked.".into() });
}

#[test]
fn the_progress_reaches_the_page_in_camel_case_without_the_token() {
    let json = serde_json::to_string(&Progress::Waiting { sign_in_link: None, code_asked: true }).unwrap();
    assert_eq!(json, r#"{"state":"waiting","signInLink":null,"codeAsked":true}"#);
    assert_eq!(serde_json::to_string(&Progress::Saved).unwrap(), r#"{"state":"saved"}"#);
}

#[test]
fn start_saves_the_token_printed_in_colour_once_the_command_exits() {
    let terms = Terminals::default();
    let script = format!("printf 'Opening browser\\n'; sleep 0.2; printf '\\033[33m{TOKEN}\\033[0m\\n\\nStore this token securely.\\n'");
    let (page, keychain) = run(&terms, &script);
    let told = until_end(&page);
    assert_eq!(told.first(), Some(&Progress::Waiting { sign_in_link: None, code_asked: false }));
    assert_eq!(told.last(), Some(&Progress::Saved));
    assert!(told.iter().all(|p| !format!("{p:?}").contains("sk-ant")), "{told:?}");
    assert_eq!(keychain.try_recv().as_deref(), Ok(TOKEN));
}

#[test]
fn the_terminal_is_wide_enough_for_the_token_on_one_line() {
    let terms = Terminals::default();
    let (page, _) = run(&terms, "stty size; exit 3");
    let Some(Progress::Failed { reason }) = until_end(&page).pop() else { panic!() };
    assert!(reason.ends_with("It said: 50 1000"), "{reason}");
}

#[test]
fn the_code_typed_in_reaches_the_command() {
    let terms = Terminals::default();
    let script = format!("echo 'https://claude.ai/oauth/authorize?x=1'; echo 'Paste code here if prompted >'; read code; [ \"$code\" = abc-123 ] && echo {TOKEN}");
    let (page, keychain) = run(&terms, &script);
    let link = Some("https://claude.ai/oauth/authorize?x=1".to_string());
    let asked = Progress::Waiting { sign_in_link: link, code_asked: true };
    while page.recv_timeout(Duration::from_secs(5)).expect("the code asked for") != asked {}
    assert!(send_code(&terms, "r1", " \n").is_err());
    send_code(&terms, "r1", " abc-123 ").unwrap();
    assert_eq!(until_end(&page).last(), Some(&Progress::Saved));
    assert_eq!(keychain.try_recv().as_deref(), Ok(TOKEN));
}

#[test]
fn cancel_ends_only_its_own_attempt_without_a_token() {
    let terms = Terminals::default();
    let (page, keychain) = run(&terms, "echo waiting; exec sleep 30");
    page.recv_timeout(Duration::from_secs(5)).unwrap();
    cancel(&terms, "another").unwrap();
    assert!(page.recv_timeout(Duration::from_millis(300)).is_err(), "another attempt's cancel ended this one");
    cancel(&terms, "r1").unwrap();
    assert!(matches!(until_end(&page).last(), Some(Progress::Failed { .. })));
    assert!(keychain.try_recv().is_err());
}

#[test]
fn a_code_is_refused_when_empty_longer_than_500_characters_or_holding_a_control_character() {
    let terms = Terminals::default();
    let refused = Err("Paste the code the sign-in page shows.".to_string());
    assert_eq!(send_code(&terms, "none", &"a".repeat(500)), Ok(()));
    assert_eq!(send_code(&terms, "none", &"a".repeat(501)), refused);
    assert_eq!(send_code(&terms, "none", "a\u{7}b"), refused);
    assert_eq!(send_code(&terms, "none", "  "), refused);
}
