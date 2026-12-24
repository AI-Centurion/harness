//! Which account's token the runs on GitHub's runners sign in with.

use super::*;

fn tried(c: &Connection, project: &str) -> Vec<String> {
    github_runner_accounts(c, project).unwrap().into_iter().map(|a| a.name).collect()
}

/// `with_deepseek` with a second Claude account, `b`.
fn three_accounts() -> Connection {
    let c = with_deepseek();
    save_names(&c, &["a".into(), "ds".into(), "b".into()]).unwrap();
    c
}

#[test]
fn automatic_tries_each_unpaused_claude_account_those_below_their_threshold_first() {
    let c = three_accounts();
    assert_eq!(tried(&c, "p"), [MAIN, "a", "b"]);
    usage_at(&c, &[(MAIN, 96.0), ("a", 50.0)]);
    assert_eq!(tried(&c, "p"), ["a", "b", MAIN]);
    set_paused(&c, "a", true).unwrap();
    assert_eq!(tried(&c, "p"), ["b", MAIN]);
}

#[test]
fn a_project_follows_the_apps_choice_until_it_has_its_own() {
    let c = three_accounts();
    set_github_runner_account(&c, "a").unwrap();
    assert_eq!((tried(&c, "p"), tried(&c, "q")), (vec!["a".into()], vec!["a".into()]));
    set_project_github_runner_account(&c, "p", MAIN).unwrap();
    assert_eq!((tried(&c, "p"), tried(&c, "q")), (vec![MAIN.into()], vec!["a".into()]));
    set_project_github_runner_account(&c, "p", AUTO).unwrap();
    assert_eq!(tried(&c, "p"), [MAIN, "a", "b"]);
    set_project_github_runner_account(&c, "p", "").unwrap();
    assert_eq!(tried(&c, "p"), ["a"]);
}

#[test]
fn a_deepseek_or_unknown_account_is_refused() {
    let c = three_accounts();
    assert_eq!(set_github_runner_account(&c, "ds"), Err("There is no Claude account named ds.".into()));
    assert_eq!(set_project_github_runner_account(&c, "p", "nobody"), Err("There is no Claude account named nobody.".into()));
    assert_eq!(github_runner_account(&c).unwrap(), AUTO);
}

#[test]
fn an_account_github_runners_use_is_not_removed() {
    let c = three_accounts();
    let log = fake_security(0);
    let project = db::create_project(&c, "Billing").unwrap();
    set_project_github_runner_account(&c, &project.id, "a").unwrap();
    assert!(remove(&c, "a").unwrap_err().starts_with("Billing uses this account."));
    set_project_github_runner_account(&c, &project.id, "").unwrap();
    set_github_runner_account(&c, "a").unwrap();
    assert!(remove(&c, "a").unwrap_err().starts_with("GitHub runners use this account."));
    assert!(!log.exists());
}
