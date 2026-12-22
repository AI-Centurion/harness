use super::*;

fn plain(text: &str) -> Item {
    Item {
        text: text.into(),
        contributor: None,
    }
}

#[test]
fn a_line_loses_its_pull_request_number_and_links() {
    assert_eq!(
        item("feat: a [button](https://x.test) (#12)"),
        Some(plain("feat: a button"))
    );
    assert_eq!(
        item("fix: keep (#notanumber)"),
        Some(plain("fix: keep (#notanumber)"))
    );
    assert_eq!(item("  (#3)"), None);
}

#[test]
fn a_fork_change_names_its_contributor() {
    let got = item("feat: dark mode (#40) Thanks @some-one (https://github.com/some-one)").unwrap();
    assert_eq!(
        got,
        Item {
            text: "feat: dark mode".into(),
            contributor: Some("some-one".into())
        }
    );
}

#[test]
fn a_credit_that_is_not_a_login_stays_in_the_text() {
    for line in [
        "fix: x Thanks @a/b (https://evil.test)",
        "fix: x Thanks @-a (u)",
        "fix: x Thanks @ (u)",
    ] {
        assert_eq!(item(line).unwrap().contributor, None, "{line}");
    }
    let long = format!("fix: x Thanks @{} (u)", "a".repeat(MAX_LOGIN + 1));
    assert_eq!(item(&long).unwrap().contributor, None);
}

#[test]
fn whats_new_reads_only_the_section() {
    let body = "intro\n## What's new\n\n- feat: one (#1)\n- fix: two (#2) Thanks @dev (https://github.com/dev)\n## Install\n- not this";
    let items = whats_new(body);
    assert_eq!(
        items,
        vec![
            plain("feat: one"),
            Item {
                text: "fix: two".into(),
                contributor: Some("dev".into())
            }
        ]
    );
}
