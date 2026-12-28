//! The GitHub accounts a person can add repositories from, for the new project page: their own account and their
//! organisations, ranked by how much they work in each; each account's repositories, latest updated first; and a new
//! repository in one of them.

use super::*;

/// How far back the pull requests a person opened count towards ranking the accounts they work in.
const RANKING_DAYS: i64 = 30;

/// A GitHub account a person can add repositories from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GithubOwner {
    pub login: String,
    /// The signed-in person's own account, not an organisation.
    pub personal: bool,
    /// The pull requests the person opened in the account's repositories in the last `RANKING_DAYS` days.
    pub recent_pull_requests: usize,
}

/// One repository of a GitHub account.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OwnerRepo {
    pub name_with_owner: String,
    /// ISO 8601, as GitHub gives it.
    pub updated_at: String,
    pub is_private: bool,
}

/// The signed-in `gh` user's own account and organisations, the one with the most pull requests the user opened in
/// the last `RANKING_DAYS` days first. Ties keep the own account first, then GitHub's order. An empty count, when
/// GitHub's search fails, leaves that order.
pub fn github_owners(home: &Path) -> Result<Vec<GithubOwner>, String> {
    let me = run("gh", home, &["api", "user", "--jq", ".login"])?.trim().to_string();
    let orgs = run("gh", home, &["org", "list"])?;
    let since = (chrono::Utc::now() - chrono::Duration::days(RANKING_DAYS)).format("%Y-%m-%d").to_string();
    let created = format!("--created=>={since}");
    let args = ["search", "prs", "--author=@me", created.as_str(), "--limit", "200", "--json", "repository", "--jq", ".[].repository.nameWithOwner"];
    let pull_request_repos = run("gh", home, &args).unwrap_or_default();
    Ok(rank_owners(&me, orgs.lines(), pull_request_repos.lines()))
}

/// `me` and `orgs` as owners, ranked by how many of `pull_request_repos` (`owner/name`, one per pull request) each owns.
pub fn rank_owners<'a>(me: &'a str, orgs: impl Iterator<Item = &'a str>, pull_request_repos: impl Iterator<Item = &'a str>) -> Vec<GithubOwner> {
    let mut counts: HashMap<String, usize> = HashMap::new();
    for repo in pull_request_repos {
        if let Some((owner, _)) = repo.split_once('/') {
            *counts.entry(owner.to_lowercase()).or_default() += 1;
        }
    }
    let logins = std::iter::once(me).chain(orgs.map(str::trim).filter(|o| !o.is_empty() && !o.eq_ignore_ascii_case(me)));
    let mut owners: Vec<GithubOwner> = logins
        .map(|login| GithubOwner { login: login.to_string(), personal: login == me, recent_pull_requests: counts.get(&login.to_lowercase()).copied().unwrap_or(0) })
        .collect();
    // Stable, so ties keep the own account first, then GitHub's order.
    owners.sort_by_key(|o| std::cmp::Reverse(o.recent_pull_requests));
    owners
}

/// The repositories of GitHub account `owner`, the latest updated first.
///
/// shortcut: at most 200, the latest pushed; page through them if someone's account has more and searching misses them.
pub fn owner_repos(home: &Path, owner: &str) -> Result<Vec<OwnerRepo>, String> {
    let out = run("gh", home, &["repo", "list", owner, "--limit", "200", "--json", "nameWithOwner,updatedAt,isPrivate"])?;
    latest_updated_first(&out)
}

/// The repositories in `gh repo list`'s JSON, the latest updated first.
pub fn latest_updated_first(json: &str) -> Result<Vec<OwnerRepo>, String> {
    let mut repos: Vec<OwnerRepo> = serde_json::from_str(json).map_err(|e| format!("Could not read GitHub's list of repositories: {e}"))?;
    // ISO 8601 times in one zone sort as text.
    repos.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
    Ok(repos)
}

/// Creates the empty private repository `name` in GitHub account `owner` and gives its `owner/name`.
pub fn create_github_repo(home: &Path, owner: &str, name: &str) -> Result<String, String> {
    let name = name.trim();
    let valid = !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c));
    if !valid {
        return Err(format!("\"{name}\" cannot be a repository name: use letters, digits, - _ and . only."));
    }
    let repo = format!("{owner}/{name}");
    run("gh", home, &["repo", "create", &repo, "--private"])?;
    Ok(repo)
}
