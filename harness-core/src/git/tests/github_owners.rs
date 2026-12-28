use super::*;

#[test]
fn rank_owners_puts_the_account_with_most_pull_requests_first() {
    let repos = ["acme/widgets", "acme/api", "will/notes", "labs/x", "acme/widgets"];
    let owners = rank_owners("will", ["labs", "acme", "quiet"].into_iter(), repos.into_iter());
    let ranked: Vec<(&str, usize, bool)> = owners.iter().map(|o| (o.login.as_str(), o.recent_pull_requests, o.personal)).collect();
    assert_eq!(ranked, [("acme", 3, false), ("will", 1, true), ("labs", 1, false), ("quiet", 0, false)]);
}

#[test]
fn rank_owners_keeps_the_own_account_first_on_ties_and_drops_blank_lines() {
    let owners = rank_owners("Will", ["", "acme", "will"].into_iter(), std::iter::empty());
    assert_eq!(owners.iter().map(|o| o.login.as_str()).collect::<Vec<_>>(), ["Will", "acme"]);
}

#[test]
fn latest_updated_first_sorts_by_update_time() {
    let json = r#"[{"nameWithOwner":"acme/old","updatedAt":"2026-01-02T00:00:00Z","isPrivate":false},
                   {"nameWithOwner":"acme/new","updatedAt":"2026-11-30T10:00:00Z","isPrivate":true}]"#;
    let repos = latest_updated_first(json).unwrap();
    assert_eq!(repos.iter().map(|r| r.name_with_owner.as_str()).collect::<Vec<_>>(), ["acme/new", "acme/old"]);
    assert!(repos[0].is_private);
}

#[test]
fn latest_updated_first_reports_unreadable_json() {
    assert!(latest_updated_first("nope").unwrap_err().starts_with("Could not read GitHub's list of repositories"));
}

#[test]
fn create_github_repo_refuses_a_name_github_would_not_take() {
    assert!(create_github_repo(Path::new("/"), "acme", "my repo").unwrap_err().contains("cannot be a repository name"));
    assert!(create_github_repo(Path::new("/"), "acme", " ").is_err());
}
