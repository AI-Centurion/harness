//! The comments on a pull request: its review threads, review bodies and conversation comments
//! (`pull_request_comments`), and whether a person may write to the repository (`can_write`).

use super::*;

/// The hidden marker `harness-command comment reply` (github-runner/comment-reply.sh) puts at the end of each reply it posts. A worker
/// posts through the user's login, so only this tells its replies apart from the user's own comments.
pub const REPLY_MARKER: &str = "<!-- harness-reply -->";

/// One comment, review or reply on a pull request, as GitHub's GraphQL API gives it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PrComment {
    /// GitHub's node id.
    pub id: String,
    /// The author's login; empty when GitHub has none, as for a deleted account.
    pub author: String,
    pub author_is_bot: bool,
    pub body: String,
    pub url: String,
    /// Not submitted yet: a pending review, or a comment in one, which only its author sees.
    pub pending: bool,
    /// Hidden on GitHub as off-topic, outdated, spam and the like.
    pub hidden: bool,
    /// A review that approves the pull request.
    pub approves: bool,
}

/// A thread of inline comments on a line of a pull request's diff.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ReviewThread {
    /// GitHub's node id, which `comment reply` takes to reply in the thread.
    pub id: String,
    pub resolved: bool,
    pub path: String,
    /// The line in the diff's new side; for an outdated thread, the line it was on.
    pub line: Option<u64>,
    /// Oldest first; the newest 100.
    pub comments: Vec<PrComment>,
}

/// Everything written on a pull request outside its description.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PullRequestComments {
    pub review_threads: Vec<ReviewThread>,
    pub reviews: Vec<PrComment>,
    /// The comments in the pull request's conversation, outside any review.
    pub conversation: Vec<PrComment>,
}

/// The pull request's connections `pull_request_comments` reads, each paged on its own.
const CONNECTIONS: [&str; 3] = ["reviewThreads", "reviews", "comments"];

const COMMENT_FIELDS: &str = "id body url isMinimized author { __typename login }";

/// One page of each of the pull request's connections whose `$<connection>` is true, after `$<connection>After`.
fn comments_query() -> String {
    format!(
        "query($owner: String!, $name: String!, $number: Int!, $reviewThreads: Boolean!, $reviews: Boolean!, $comments: Boolean!,
  $reviewThreadsAfter: String, $reviewsAfter: String, $commentsAfter: String) {{
  repository(owner: $owner, name: $name) {{
    pullRequest(number: $number) {{
      reviewThreads(first: 100, after: $reviewThreadsAfter) @include(if: $reviewThreads) {{
        pageInfo {{ hasNextPage endCursor }}
        nodes {{ id isResolved path line originalLine comments(last: 100) {{ nodes {{ {COMMENT_FIELDS} state }} }} }}
      }}
      reviews(first: 100, after: $reviewsAfter) @include(if: $reviews) {{
        pageInfo {{ hasNextPage endCursor }}
        nodes {{ {COMMENT_FIELDS} state }}
      }}
      comments(first: 100, after: $commentsAfter) @include(if: $comments) {{
        pageInfo {{ hasNextPage endCursor }}
        nodes {{ {COMMENT_FIELDS} }}
      }}
    }}
  }}
}}"
    )
}

/// Every review thread, review and conversation comment of pull request `number` in the repository at `cwd`. One GraphQL
/// call while each kind has at most 100; then one more per further page, of only the kinds that have one.
pub fn pull_request_comments(cwd: &Path, number: u64) -> Result<PullRequestComments, String> {
    let mut found = PullRequestComments::default();
    let mut pages: Vec<(&str, Option<String>)> = CONNECTIONS.iter().map(|c| (*c, None)).collect();
    while !pages.is_empty() {
        let answer = comments_page(cwd, number, &pages)?;
        let pr = &answer["data"]["repository"]["pullRequest"];
        if pr.is_null() {
            return Err(format!("GitHub has no pull request #{number} here."));
        }
        let mut next = Vec::new();
        for (connection, _) in &pages {
            add_nodes(&mut found, connection, &pr[*connection]);
            if let Some(cursor) = next_cursor(&pr[*connection]["pageInfo"])? {
                next.push((*connection, Some(cursor)));
            }
        }
        pages = next;
    }
    Ok(found)
}

/// Adds the nodes of one page of `connection` (`page`) to `found`.
fn add_nodes(found: &mut PullRequestComments, connection: &str, page: &Value) {
    let nodes = page["nodes"].as_array().into_iter().flatten();
    match connection {
        "reviewThreads" => found.review_threads.extend(nodes.map(review_thread)),
        "reviews" => found.reviews.extend(nodes.map(pr_comment)),
        _ => found.conversation.extend(nodes.map(pr_comment)),
    }
}

/// The cursor of the page after the one whose `pageInfo` is `page_info`; None on the last page.
fn next_cursor(page_info: &Value) -> Result<Option<String>, String> {
    if page_info["hasNextPage"] != true {
        return Ok(None);
    }
    Ok(Some(page_info["endCursor"].as_str().ok_or("GitHub gave no cursor for the next page.")?.to_string()))
}

/// The answer to `comments_query` for the connections in `pages`, each after its cursor.
fn comments_page(cwd: &Path, number: u64, pages: &[(&str, Option<String>)]) -> Result<Value, String> {
    let mut vars = vec![format!("number={number}")];
    for connection in CONNECTIONS {
        let page = pages.iter().find(|(c, _)| *c == connection);
        vars.push(format!("{connection}={}", page.is_some()));
    }
    // -f: a cursor stays a string even if it reads as a number.
    let cursors: Vec<String> = pages.iter().filter_map(|(c, after)| after.as_ref().map(|a| format!("{c}After={a}"))).collect();
    let query = format!("query={}", comments_query());
    let mut args = vec!["api", "graphql", "-F", "owner={owner}", "-F", "name={repo}"];
    args.extend(vars.iter().flat_map(|v| ["-F", v.as_str()]));
    args.extend(cursors.iter().flat_map(|c| ["-f", c.as_str()]));
    args.extend(["-f", query.as_str()]);
    let out = run("gh", cwd, &args)?;
    serde_json::from_str(&out).map_err(|e| e.to_string())
}

/// A review thread `node` of `comments_query`.
fn review_thread(node: &Value) -> ReviewThread {
    ReviewThread {
        id: node["id"].as_str().unwrap_or_default().to_string(),
        resolved: node["isResolved"] == true,
        path: node["path"].as_str().unwrap_or_default().to_string(),
        line: node["line"].as_u64().or_else(|| node["originalLine"].as_u64()),
        comments: node["comments"]["nodes"].as_array().into_iter().flatten().map(pr_comment).collect(),
    }
}

/// A comment or review `node` of `comments_query`.
fn pr_comment(node: &Value) -> PrComment {
    let text = |v: &Value| v.as_str().unwrap_or_default().to_string();
    PrComment {
        id: text(&node["id"]),
        author: text(&node["author"]["login"]),
        author_is_bot: node["author"]["__typename"] == "Bot",
        body: text(&node["body"]),
        url: text(&node["url"]),
        pending: node["state"] == "PENDING",
        hidden: node["isMinimized"] == true,
        approves: node["state"] == "APPROVED",
    }
}

/// How long `can_write` trusts an answer.
const PERMISSION_KEPT: Duration = Duration::from_secs(10 * 60);

/// Whether `can_write` still trusts an answer GitHub gave `age` ago.
pub(super) fn still_trusted(age: Duration) -> bool {
    age < PERMISSION_KEPT
}

/// `can_write`'s answers, by repository folder and login, with when GitHub gave each.
type PermissionAnswers = HashMap<(PathBuf, String), (Instant, bool)>;

/// Whether `login` may write to the repository at `cwd`: GitHub gives them write, maintain or admin permission on it. Asked
/// of GitHub at most every `PERMISSION_KEPT` per person; a failed lookup is not kept, so the next call asks again.
/// Not the comment's `authorAssociation`: a member of the organisation may only read.
pub fn can_write(cwd: &Path, login: &str) -> Result<bool, String> {
    static ANSWERS: LazyLock<Mutex<PermissionAnswers>> = LazyLock::new(Mutex::default);
    if login.is_empty() || !login.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return Ok(false);
    }
    let key = (cwd.to_path_buf(), login.to_string());
    let kept = ANSWERS.lock().unwrap_or_else(|e| e.into_inner()).get(&key).filter(|(at, _)| still_trusted(at.elapsed())).map(|(_, answer)| *answer);
    if let Some(answer) = kept {
        return Ok(answer);
    }
    let answer = match run("gh", cwd, &["api", &format!("repos/{{owner}}/{{repo}}/collaborators/{login}/permission"), "--jq", ".permission"]) {
        Ok(permission) => matches!(permission.trim(), "admin" | "maintain" | "write"),
        // No such user any more.
        Err(e) if e.contains("HTTP 404") => false,
        Err(e) => return Err(format!("Could not ask GitHub whether {login} may write to the repository: {e}")),
    };
    ANSWERS.lock().unwrap_or_else(|e| e.into_inner()).insert(key, (Instant::now(), answer));
    Ok(answer)
}
