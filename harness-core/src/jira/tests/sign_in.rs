use super::*;
use crate::jira::site::site_address;

#[test]
fn a_site_is_read_from_its_name_or_any_address_on_it() {
    for typed in [
        "acme",
        "acme.atlassian.net",
        " https://ACME.atlassian.net/ ",
        "https://acme.atlassian.net/browse/ABC-1?x=1",
    ] {
        assert_eq!(
            site_address(typed).as_deref(),
            Ok("https://acme.atlassian.net"),
            "{typed}"
        );
    }
}

#[test]
fn a_site_off_jira_cloud_is_refused() {
    for typed in [
        "",
        "jira.example.com",
        "https://atlassian.net",
        "acme.atlassian.net.evil.com",
        "https://evil.com@acme.atlassian.net",
        "acme.atlassian.net:8443",
    ] {
        assert!(site_address(typed).is_err(), "{typed}");
    }
}

#[test]
fn an_issue_address_must_be_on_the_connected_site() {
    let site = "https://acme.atlassian.net";
    assert_eq!(
        issue_key(site, "https://acme.atlassian.net/browse/ABC-12"),
        Ok("ABC-12")
    );
    for url in [
        "https://other.atlassian.net/browse/ABC-12",
        "https://acme.atlassian.net/browse/ABC",
        "https://acme.atlassian.net/browse/ABC-1/../x",
    ] {
        assert!(issue_key(site, url).is_err(), "{url}");
    }
}

#[test]
fn signing_in_sends_the_token_on_stdin_and_reads_the_name() {
    let log = fake_curl(&[(200, r#"{"displayName":"Ada L"}"#)]);
    let account = sign_in("acme", " ada@acme.test ", "secret-token").unwrap();
    assert_eq!(
        (account.name.as_str(), account.api.as_str()),
        ("Ada L", "https://acme.atlassian.net")
    );
    let arguments = std::fs::read_to_string(log.with_file_name("arguments")).unwrap();
    assert_eq!(arguments.trim(), "--config -");
    // ada@acme.test:secret-token
    assert!(std::fs::read_to_string(log)
        .unwrap()
        .contains("Authorization: Basic YWRhQGFjbWUudGVzdDpzZWNyZXQtdG9rZW4="));
}

#[test]
fn a_token_with_scopes_is_used_through_the_gateway() {
    fake_curl(&[
        (401, ""),
        (200, r#"{"cloudId":"c-1"}"#),
        (200, r#"{"displayName":"Ada"}"#),
    ]);
    assert_eq!(
        sign_in("acme", "ada@acme.test", "t").unwrap().api,
        "https://api.atlassian.com/ex/jira/c-1"
    );
}

#[test]
fn a_wrong_token_says_so() {
    fake_curl(&[(401, ""), (200, r#"{"cloudId":"c-1"}"#), (401, "")]);
    assert_eq!(
        sign_in("acme", "ada@acme.test", "t"),
        Err("Jira did not accept this email and API token.".into())
    );
}
