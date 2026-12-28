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

/// A repository whose fake `gh` answers with `script`, a shell `case` on gh's arguments.
fn gh_repo(name: &str, script: &str) -> PathBuf {
    fake_gh_on_path();
    let dir = repo(name);
    std::fs::write(dir.join(".git/gh-ref"), script).unwrap();
    dir
}

const ACCOUNTS: &str = r#"case "$1" in
  api) echo will ;;
  org) printf 'acme\nlabs\n' ;;
  search) printf 'acme/widgets\nacme/api\nlabs/x\n' ;;
esac
"#;

#[test]
fn github_owners_ranks_the_signed_in_account_and_its_organisations_by_this_months_pull_requests() {
    let dir = gh_repo("github-owners", ACCOUNTS);
    let owners = github_owners(&dir).unwrap();
    let ranked: Vec<(&str, usize, bool)> = owners.iter().map(|o| (o.login.as_str(), o.recent_pull_requests, o.personal)).collect();
    assert_eq!(ranked, [("acme", 2, false), ("labs", 1, false), ("will", 0, true)]);
    let calls = gh_calls(&dir);
    let since = (chrono::Utc::now() - chrono::Duration::days(30)).format("%Y-%m-%d").to_string();
    assert_eq!(calls[0], "api user --jq .login");
    assert_eq!(calls[1], "org list");
    assert_eq!(calls[2], format!("search prs --author=@me --created=>={since} --limit 200 --json repository --jq .[].repository.nameWithOwner"));
}

#[test]
fn github_owners_keeps_the_accounts_unranked_when_the_search_fails() {
    let dir = gh_repo("github-owners-no-search", "case \"$1\" in api) echo will ;; org) echo acme ;; search) exit 1 ;; esac\n");
    let owners = github_owners(&dir).unwrap();
    assert_eq!(owners.iter().map(|o| (o.login.as_str(), o.recent_pull_requests)).collect::<Vec<_>>(), [("will", 0), ("acme", 0)]);
}

#[test]
fn github_owners_fails_when_gh_is_not_signed_in_or_cannot_list_organisations() {
    let dir = gh_repo("github-owners-signed-out", "echo 'not logged in' >&2; exit 1\n");
    assert!(github_owners(&dir).unwrap_err().contains("not logged in"));
    let dir = gh_repo("github-owners-no-orgs", "case \"$1\" in api) echo will ;; *) echo 'no orgs' >&2; exit 1 ;; esac\n");
    assert!(github_owners(&dir).unwrap_err().contains("no orgs"));
}

#[test]
fn owner_repos_lists_an_accounts_repositories_latest_updated_first() {
    let json = r#"[{"nameWithOwner":"acme/old","updatedAt":"2026-01-02T00:00:00Z","isPrivate":false},{"nameWithOwner":"acme/new","updatedAt":"2026-11-30T00:00:00Z","isPrivate":true}]"#;
    let dir = gh_repo("owner-repos", &format!("echo '{json}'\n"));
    let repos = owner_repos(&dir, "acme").unwrap();
    assert_eq!(repos.iter().map(|r| r.name_with_owner.as_str()).collect::<Vec<_>>(), ["acme/new", "acme/old"]);
    assert_eq!(gh_calls(&dir), ["repo list acme --limit 200 --json nameWithOwner,updatedAt,isPrivate"]);
    let dir = gh_repo("owner-repos-fails", "echo 'not found' >&2; exit 1\n");
    assert!(owner_repos(&dir, "nobody").unwrap_err().contains("not found"));
}

#[test]
fn create_github_repo_creates_a_private_repository_and_gives_its_full_name() {
    let dir = gh_repo("create-repo", "true\n");
    assert_eq!(create_github_repo(&dir, "acme", " my-app_2.0 ").unwrap(), "acme/my-app_2.0");
    assert_eq!(gh_calls(&dir), ["repo create acme/my-app_2.0 --private"]);
    let dir = gh_repo("create-repo-taken", "echo 'name already exists' >&2; exit 1\n");
    assert!(create_github_repo(&dir, "acme", "taken").unwrap_err().contains("name already exists"));
}

#[test]
fn rank_owners_skips_a_search_line_that_names_no_owner() {
    let owners = rank_owners("will", ["acme"].into_iter(), ["noslash", "acme/x"].into_iter());
    assert_eq!(owners.iter().map(|o| (o.login.as_str(), o.recent_pull_requests)).collect::<Vec<_>>(), [("acme", 1), ("will", 0)]);
}
