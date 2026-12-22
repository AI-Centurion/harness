//! The briefs Harness writes itself: detached heads, failing checks, conflicts, changes and the code-quality steps.

use super::*;

/// The briefs Harness writes itself, for follow-up work on a pull request (`add_finishing`).
pub(super) const DETACHED: &str =
    prompts::text(include_str!("../../../prompts/briefs/detached.md"));
pub(super) const CHECKS: &str = prompts::text(include_str!("../../../prompts/briefs/checks.md"));
pub(super) const CONFLICT: &str =
    prompts::text(include_str!("../../../prompts/briefs/conflict.md"));
pub(super) const CONFLICTS: &str =
    prompts::text(include_str!("../../../prompts/briefs/conflicts.md"));
pub(super) const CONFLICT_MERGE: &str =
    prompts::text(include_str!("../../../prompts/briefs/conflict-merge.md"));
pub(super) const CHANGE: &str = prompts::text(include_str!("../../../prompts/briefs/change.md"));
pub(super) const CHANGE_SAME_PR: &str =
    prompts::text(include_str!("../../../prompts/briefs/change-same-pr.md"));
pub(super) const DEKLONK: &str = prompts::text(include_str!("../../../prompts/briefs/deklonk.md"));
pub(super) const TESTS: &str = prompts::text(include_str!("../../../prompts/briefs/tests.md"));
pub(super) const SPLIT: &str = prompts::text(include_str!("../../../prompts/briefs/split.md"));
pub(super) const MUTATION: &str =
    prompts::text(include_str!("../../../prompts/briefs/mutation.md"));
pub(super) const CLEAN: &str = prompts::text(include_str!("../../../prompts/briefs/clean.md"));
pub(super) const QUALITY_PR: &str =
    prompts::text(include_str!("../../../prompts/briefs/quality-pr.md"));

/// What a worker on an open pull request's branch is told of the working tree Harness took for it: detached, because git
/// checks a branch out in only one tree and another tree (the user's, running the app) may have it.
pub(super) fn detached(branch: &str) -> String {
    prompts::fill(DETACHED, &[("branch", branch)])
}

/// What the item's worker does to fix the failed checks `failing` on pull request `number`.
pub(super) fn checks_brief(number: i64, title: &str, branch: &str, failing: &str) -> String {
    prompts::fill(
        CHECKS,
        &[
            ("number", &number.to_string()),
            ("title", title),
            ("branch", branch),
            ("failing", failing),
            ("detached", &detached(branch)),
        ],
    )
}

/// What a `conflict` item's worker does to resolve the conflicts of the pull requests `prs` with their base branches
/// (each one's `note`, when known), one after another, each in its own working tree (`worktree`) or, with none, in the
/// worker's, which has the first such one's branch checked out detached. One pull request with no tree of its own gets
/// a one-line brief: the worker's message names its branch and tree. Each brief has the worker merge each pull request
/// once its checks pass, before the next, except one that waits for the user.
pub(super) fn conflict_brief(prs: &[db::MergedPr]) -> String {
    if let [pr] = prs {
        if pr.worktree.is_none() {
            return prompts::fill(
                CONFLICT,
                &[
                    ("number", &pr.number.to_string()),
                    ("waits", waits(pr)),
                    ("merge", CONFLICT_MERGE),
                ],
            );
        }
    }
    let list: String = prs
        .iter()
        .map(|pr| {
            let tree = pr
                .worktree
                .as_ref()
                .map_or("your working tree".to_string(), |w| {
                    format!("its own working tree `{w}`")
                });
            let base = if pr.note.is_empty() {
                String::new()
            } else {
                format!(", base branch `{}`", pr.note)
            };
            format!(
                "- #{} ({}): branch `{}`{base}, in {tree}{}\n",
                pr.number,
                pr.title,
                pr.branch,
                waits(pr)
            )
        })
        .collect();
    let number = prs
        .first()
        .map_or(String::new(), |pr| pr.number.to_string());
    let shared = prs
        .iter()
        .find(|pr| pr.worktree.is_none())
        .map_or(String::new(), |pr| detached(&pr.branch));
    prompts::fill(
        CONFLICTS,
        &[
            ("list", &list),
            ("number", &number),
            ("detached", &shared),
            ("merge", CONFLICT_MERGE),
        ],
    )
}

/// What follows conflict pull request `pr` where a brief or message names it: that it is not to be merged, when its item
/// waits for the user; else nothing.
pub(super) fn waits(pr: &db::MergedPr) -> &'static str {
    if pr.waits_for_user {
        "; it waits for the user: do not merge it"
    } else {
        ""
    }
}

/// What the item's worker does to make the change `instruction` on pull request `number`: it goes on the same pull request.
pub(super) fn change_brief(number: i64, title: &str, branch: &str, instruction: &str) -> String {
    let number = number.to_string();
    let how = prompts::fill(CHANGE_SAME_PR, &[("number", &number), ("branch", branch)]);
    prompts::fill(
        CHANGE,
        &[
            ("number", &number),
            ("title", title),
            ("instruction", instruction),
            ("detached", &detached(branch)),
            ("how", &how),
        ],
    )
}

/// The title and brief of a code-quality item of kind `kind` (queue.rs `CODE_QUALITY`) for pull request `number`, whose
/// worker runs that step on the code it changed in a pull request into its branch `branch` (its Code quality menu adds
/// it); None for any other kind.
pub(super) fn quality_brief(
    kind: &str,
    number: i64,
    title: &str,
    branch: &str,
) -> Option<(String, String)> {
    let (step, brief, nothing) = match kind {
        "tests" => (
            "Add unit test coverage to",
            TESTS,
            "that pull request changed or added no function",
        ),
        "split" => (
            "Split the large files of",
            SPLIT,
            "no file it changed needs splitting",
        ),
        "mutation" => (
            "Run mutation testing on",
            MUTATION,
            "that pull request changed or added no function",
        ),
        "clean" => (
            "Run clean code on",
            CLEAN,
            "no function it changed or added scores CRAP 10 or more",
        ),
        "deklonk" => (
            "Run /harness:deklonk on",
            DEKLONK,
            "that pull request changed or added no function",
        ),
        _ => return None,
    };
    let pr = prompts::fill(
        QUALITY_PR,
        &[("prefix", kind), ("branch", branch), ("nothing", nothing)],
    );
    let number = number.to_string();
    let md = prompts::fill(
        brief,
        &[
            ("number", &number),
            ("title", title),
            ("detached", &detached(branch)),
            ("pr", &pr),
        ],
    );
    Some((format!("{step} pull request #{number}: {title}"), md))
}
