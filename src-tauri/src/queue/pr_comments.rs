//! Which comments on an item's pull request go to its worker (`comments_to_hand_over`), and whether the worker has
//! answered those it was given (`awaits_answer`). `check_pr` hands them over (`report_comments`) and keeps the worker
//! and the merge while it answers.

use super::*;
use crate::git::{PrComment, PullRequestComments, ReviewThread, REPLY_MARKER};

/// What a worker is told about each comment (`PR_COMMENTS`).
pub(super) const PR_COMMENTS: &str = prompts::text(include_str!("../../../prompts/messages/pr-comments.md"));

/// The most characters of a comment's text the message quotes; the link has the rest.
const MOST_QUOTED: usize = 4000;

/// A comment that goes to the item's worker.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct WorkerComment {
    /// GitHub's id of the comment, recorded once it is handed over.
    pub id: String,
    /// What `harness-command comment reply` takes: the thread's id for an inline comment, else the comment's own.
    pub reply_id: String,
    pub author: String,
    pub author_is_bot: bool,
    /// Where it was written: `src/a.rs line 12`, `a review` or `the conversation`.
    pub place: String,
    pub body: String,
    pub url: String,
}

/// What `check_pr` learned about the comments on an item's open pull request.
#[derive(Debug, Default, PartialEq)]
pub(super) struct CommentsForWorker {
    /// Those to give its worker now.
    pub new: Vec<WorkerComment>,
    /// Some comment given to it earlier has neither a marked reply nor a resolved thread.
    pub awaiting_answer: bool,
}

/// Items that fix another item's pull request, or one Harness did not open: that item, or the user, has its comments.
pub(super) fn works_on_another_pr(item: &QueueItem) -> bool {
    matches!(item.kind.as_deref(), Some("conflict" | "checks" | "change"))
}

/// The comments on `item`'s pull request `pr` (`number`, read in `folder`) for its worker. Nothing when the pull request is
/// not open or not the item's own, or when GitHub could not be read, which is logged: the next poll asks again.
pub(super) fn comments_for_worker(app: &AppHandle, folder: &str, item: &QueueItem, number: i64, pr: &Value) -> CommentsForWorker {
    if pr["state"] != "OPEN" || works_on_another_pr(item) {
        return CommentsForWorker::default();
    }
    let read = || -> Result<CommentsForWorker, String> {
        let cwd = Path::new(folder);
        let comments = crate::git::pull_request_comments(cwd, number as u64)?;
        let handed_over = with_db(&app.state::<Db>(), |c| db::handed_over_comments(c, item.id))?;
        let new = comments_to_hand_over(&comments, &handed_over, &mut |login| crate::git::can_write(cwd, login))?;
        Ok(CommentsForWorker { new, awaiting_answer: awaits_answer(&comments, &handed_over) })
    };
    read().unwrap_or_else(|e| {
        eprintln!("queue: item {}: pull request #{number}'s comments: {e}", item.id);
        CommentsForWorker::default()
    })
}

/// Whether `comment` may call for work whoever wrote it: it has text and an author, is submitted, not hidden, and is not
/// a worker's reply.
fn readable(comment: &PrComment) -> bool {
    !comment.body.trim().is_empty() && !comment.author.is_empty() && !comment.pending && !comment.hidden && !comment.body.contains(REPLY_MARKER)
}

/// The comments of `comments` not yet in `handed_over` that call for work: inline comments in unresolved threads and
/// review bodies by bots or by people who may write to the repository (`can_write`), and conversation comments by such
/// people. A bot's answer to a worker's reply, an approval's text and a bot's conversation comment (coverage, deploys)
/// call for none. A failed `can_write` fails it all, so no work starts on half the comments.
pub(super) fn comments_to_hand_over(comments: &PullRequestComments, handed_over: &HashSet<String>, can_write: &mut dyn FnMut(&str) -> Result<bool, String>) -> Result<Vec<WorkerComment>, String> {
    let mut found: Vec<WorkerComment> = comments.review_threads.iter().filter(|t| !t.resolved).flat_map(inline_comments).collect();
    let reviews = comments.reviews.iter().filter(|r| readable(r) && !r.approves).map(|r| worker_comment(r, &r.id, "a review"));
    let conversation = comments.conversation.iter().filter(|c| readable(c) && !c.author_is_bot).map(|c| worker_comment(c, &c.id, "the conversation"));
    found.extend(reviews.chain(conversation));
    keep_bots_and_writers(found.into_iter().filter(|c| !handed_over.contains(&c.id)), can_write)
}

/// The comments of `thread` that may call for work: all that are `readable` but a bot's answer to a worker's reply.
fn inline_comments(thread: &ReviewThread) -> Vec<WorkerComment> {
    let place = match thread.line {
        Some(line) => format!("{} line {line}", thread.path),
        None => thread.path.clone(),
    };
    let answers_a_reply = |i: usize| i > 0 && thread.comments[i - 1].body.contains(REPLY_MARKER);
    let calls_for_work = |(i, comment): &(usize, &PrComment)| readable(comment) && !(comment.author_is_bot && answers_a_reply(*i));
    thread.comments.iter().enumerate().filter(calls_for_work).map(|(_, comment)| worker_comment(comment, &thread.id, &place)).collect()
}

/// Those of `comments` written by a bot or by someone who may write to the repository (`can_write`).
fn keep_bots_and_writers(comments: impl Iterator<Item = WorkerComment>, can_write: &mut dyn FnMut(&str) -> Result<bool, String>) -> Result<Vec<WorkerComment>, String> {
    let mut kept = Vec::new();
    for comment in comments {
        if comment.author_is_bot || can_write(&comment.author)? {
            kept.push(comment);
        }
    }
    Ok(kept)
}

fn worker_comment(comment: &PrComment, reply_id: &str, place: &str) -> WorkerComment {
    WorkerComment {
        id: comment.id.clone(),
        reply_id: reply_id.to_string(),
        author: comment.author.clone(),
        author_is_bot: comment.author_is_bot,
        place: place.to_string(),
        body: comment.body.clone(),
        url: comment.url.clone(),
    }
}

/// Whether some comment in `handed_over` still waits for the worker's answer: an inline one whose thread is unresolved with
/// no marked reply after it, or a review or conversation comment that no marked conversation comment links to. One
/// deleted since needs no answer.
pub(super) fn awaits_answer(comments: &PullRequestComments, handed_over: &HashSet<String>) -> bool {
    let inline = comments.review_threads.iter().filter(|t| !t.resolved).any(|t| {
        t.comments.iter().enumerate().any(|(i, c)| handed_over.contains(&c.id) && !t.comments[i + 1..].iter().any(|later| later.body.contains(REPLY_MARKER)))
    });
    let replied = |url: &str| comments.conversation.iter().any(|c| c.body.contains(REPLY_MARKER) && c.body.contains(url));
    let elsewhere = comments.reviews.iter().chain(&comments.conversation).any(|c| handed_over.contains(&c.id) && !c.url.is_empty() && !replied(&c.url));
    inline || elsewhere
}

/// What `item`'s worker is told about `comments` on its pull request `number`.
pub(super) fn comments_message(number: i64, comments: &[WorkerComment]) -> String {
    let list: Vec<String> = comments.iter().map(comment_entry).collect();
    prompts::fill(PR_COMMENTS, &[("number", &number.to_string()), ("comments", &list.join("\n\n"))])
}

/// `failure`, the message about pull request `number`'s failed checks, followed by the message about `comments` that
/// came in the same poll, so one worker gets both.
pub(super) fn failure_with_comments(failure: String, number: i64, comments: &[WorkerComment]) -> String {
    if comments.is_empty() {
        return failure;
    }
    format!("{failure}\n\n{}", comments_message(number, comments))
}

/// The ids of `comments` to record as handed over: none when no one was `told`, so the next poll tries again.
pub(super) fn handed_over_ids(comments: &[WorkerComment], told: &Told) -> Vec<String> {
    if *told == Told::Nobody {
        return Vec::new();
    }
    comments.iter().map(|c| c.id.clone()).collect()
}

/// One comment as the message lists it, its text quoted line by line.
fn comment_entry(comment: &WorkerComment) -> String {
    let mut body: String = comment.body.trim().chars().take(MOST_QUOTED).collect();
    if comment.body.trim().chars().count() > MOST_QUOTED {
        body.push_str(" [cut here: read the rest at the link]");
    }
    let quoted: Vec<String> = body.lines().map(|l| format!("> {l}")).collect();
    format!(
        "Reply id: {}\nBy {} on {}\nLink: {}\nText:\n{}",
        comment.reply_id,
        comment.author,
        comment.place,
        comment.url,
        quoted.join("\n")
    )
}
