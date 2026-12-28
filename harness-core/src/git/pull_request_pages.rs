//! The open pull requests of a repository, read from GitHub's GraphQL API a page at a time and shaped as
//! `gh pr list --json` gives them.

use super::*;

/// Pull requests asked for per page. GitHub refuses a page of a repository whose pull requests carry many checks,
/// reviews and files with "Resource limits for this query exceeded"; such a page is asked again smaller.
pub(super) const PAGE_SIZE: u32 = 25;

/// The answers that mean GitHub found a page too heavy: its limit on what one query may touch, or the gateway
/// giving up on a query that ran too long (a page of 100 kubernetes/kubernetes pull requests gets HTTP 502).
const PAGE_TOO_LARGE: [&str; 3] = ["Resource limits for this query exceeded", "HTTP 502", "HTTP 504"];

const ROLLUP_NODES: &str = "nodes { __typename ... on CheckRun { name status conclusion startedAt completedAt detailsUrl } ... on StatusContext { context state targetUrl createdAt } }";

/// One page of open pull requests, newest first, with what `fetch_pull_requests` reads of each.
fn page_query() -> String {
    format!(
        "query($owner: String!, $name: String!, $first: Int!, $after: String) {{
  repository(owner: $owner, name: $name) {{
    pullRequests(states: OPEN, first: $first, after: $after, orderBy: {{field: CREATED_AT, direction: DESC}}) {{
      pageInfo {{ hasNextPage endCursor }}
      nodes {{
        number title body headRefName headRefOid baseRefName url state isDraft mergeable mergeStateStatus reviewDecision changedFiles
        author {{ __typename login }}
        reviewRequests(first: 100) {{ nodes {{ requestedReviewer {{ __typename ... on User {{ login }} ... on Bot {{ login }} ... on Mannequin {{ login }} ... on Team {{ name slug }} }} }} }}
        latestReviews(first: 100) {{ nodes {{ author {{ __typename login }} state }} }}
        files(first: 100) {{ nodes {{ path }} }}
        commits(last: 1) {{ nodes {{ commit {{ statusCheckRollup {{ contexts(first: 100) {{ pageInfo {{ hasNextPage endCursor }} {ROLLUP_NODES} }} }} }} }} }}
      }}
    }}
  }}
}}"
    )
}

/// The checks of one pull request's head after cursor `$after`, for one with more than a page of them.
fn checks_query() -> String {
    format!(
        "query($owner: String!, $name: String!, $number: Int!, $after: String) {{
  repository(owner: $owner, name: $name) {{
    pullRequest(number: $number) {{
      commits(last: 1) {{ nodes {{ commit {{ statusCheckRollup {{ contexts(first: 100, after: $after) {{ pageInfo {{ hasNextPage endCursor }} {ROLLUP_NODES} }} }} }} }} }}
    }}
  }}
}}"
    )
}

/// Runs GraphQL `query` on the repository at `cwd` with the number `count` (`name=value`) and, when given, the cursor `after`.
fn graphql(cwd: &Path, query: &str, count: &str, after: Option<&str>) -> Result<Value, String> {
    let (query, after) = (format!("query={query}"), after.map(|a| format!("after={a}")));
    let mut args = vec!["api", "graphql", "-F", "owner={owner}", "-F", "name={repo}", "-F", count, "-f", &query];
    // -f: a cursor stays a string even if it reads as a number.
    args.extend(after.iter().flat_map(|a| ["-f", a.as_str()]));
    let out = run("gh", cwd, &args)?;
    serde_json::from_str(&out).map_err(|e| e.to_string())
}

/// Every open pull request of the repository at `cwd`, as `gh pr list --json` with the fields `fetch_pull_requests`
/// asks gives them, each once. A refused page is asked again smaller, down to one pull request; any other failure fails it all.
pub(super) fn open_pull_requests(cwd: &Path) -> Result<Vec<Value>, String> {
    let (mut prs, mut seen, mut after) = (Vec::new(), HashSet::new(), None::<String>);
    loop {
        let answer = page_at(cwd, after.as_deref())?;
        let page = &answer["data"]["repository"]["pullRequests"];
        for node in page["nodes"].as_array().into_iter().flatten() {
            if seen.insert(node["number"].as_u64()) {
                prs.push(list_entry(cwd, node)?);
            }
        }
        if page["pageInfo"]["hasNextPage"] != true {
            return Ok(prs);
        }
        after = Some(page["pageInfo"]["endCursor"].as_str().ok_or("GitHub gave no cursor for the next page.")?.to_string());
    }
}

/// The page of open pull requests at cursor `after` (the first page without one), of `PAGE_SIZE` or, while GitHub
/// refuses it as too large, half as many each time, down to one.
fn page_at(cwd: &Path, after: Option<&str>) -> Result<Value, String> {
    let mut size = PAGE_SIZE;
    loop {
        match graphql(cwd, &page_query(), &format!("first={size}"), after) {
            Err(e) if size > 1 && PAGE_TOO_LARGE.iter().any(|t| e.contains(t)) => size /= 2,
            answer => return answer.map_err(plain_list_error),
        }
    }
}

/// `login` of `author` as gh gives it: a bot's with "app/" in front (`app/dependabot`).
fn gh_login(author: &Value) -> Value {
    match author["login"].as_str() {
        Some(login) if author["__typename"] == "Bot" => format!("app/{login}").into(),
        _ => author["login"].clone(),
    }
}

/// The nodes of connection `connection`, or an empty list.
fn nodes(connection: &Value) -> Vec<Value> {
    connection["nodes"].as_array().cloned().unwrap_or_default()
}

/// GraphQL pull request `node` reshaped as `gh pr list --json` gives it, with all its head's checks.
fn list_entry(cwd: &Path, node: &Value) -> Result<Value, String> {
    let mut pr = node.clone();
    let contexts = &node["commits"]["nodes"][0]["commit"]["statusCheckRollup"]["contexts"];
    let mut rollup = nodes(contexts);
    if contexts["pageInfo"]["hasNextPage"] == true {
        rollup.extend(remaining_checks(cwd, node["number"].as_u64().unwrap_or_default(), &contexts["pageInfo"]["endCursor"])?);
    }
    pr["statusCheckRollup"] = rollup.into();
    pr["author"] = serde_json::json!({ "login": gh_login(&node["author"]) });
    pr["reviewRequests"] = nodes(&node["reviewRequests"]).into_iter().map(|r| r["requestedReviewer"].clone()).collect();
    pr["latestReviews"] = nodes(&node["latestReviews"]).into_iter().map(|r| serde_json::json!({ "author": { "login": gh_login(&r["author"]) }, "state": r["state"] })).collect();
    pr["files"] = nodes(&node["files"]).into();
    // Always an object: the assignments above would have panicked on anything else.
    pr.as_object_mut().into_iter().for_each(|o| drop(o.remove("commits")));
    Ok(pr)
}

/// The checks of pull request `number`'s head after cursor `after`, a page of 100 at a time.
fn remaining_checks(cwd: &Path, number: u64, after: &Value) -> Result<Vec<Value>, String> {
    let (mut found, mut after) = (Vec::new(), after.as_str().map(String::from));
    while let Some(cursor) = after {
        let answer = graphql(cwd, &checks_query(), &format!("number={number}"), Some(&cursor))?;
        let contexts = &answer["data"]["repository"]["pullRequest"]["commits"]["nodes"][0]["commit"]["statusCheckRollup"]["contexts"];
        found.extend(nodes(contexts));
        after = contexts["pageInfo"]["endCursor"].as_str().filter(|_| contexts["pageInfo"]["hasNextPage"] == true).map(String::from);
    }
    Ok(found)
}
