//! Joining merged pull requests' conflicts into one open conflict item.

use super::*;

/// One `conflict` item per repository: a conflicting pull request joins the one in `folder` whose worker is running
/// (`acts`), else the queued one whose worker has not started.
pub(super) fn open_conflict<'a>(items: &'a [QueueItem], folder: &str) -> Option<&'a QueueItem> {
    let conflicts = || {
        items.iter().filter(|i| {
            i.kind.as_deref() == Some("conflict")
                && i.pr_folder.as_deref() == Some(folder)
                && !i.merged_prs.is_empty()
        })
    };
    conflicts()
        .find(|i| i.worker_pane.is_some() && acts(i) && i.state != "queued")
        .or_else(|| conflicts().find(|i| i.state == "queued" && i.worker_pane.is_none()))
}

/// Pull request `pr` joins the conflict item of `folder` among `items` (`open_conflict`): its description and pull
/// requests list it. A running worker is told about it, and goes back to work if it had reported done. Returns the item's id
/// and its new brief; None when there is no such item, or its worker started or closed in between, and the pull
/// request gets an item of its own.
pub(super) fn join_conflict(
    c: &rusqlite::Connection,
    items: &[QueueItem],
    folder: &str,
    pr: &db::MergedPr,
) -> Result<Option<(i64, String)>, String> {
    let Some(item) = open_conflict(items, folder) else {
        return Ok(None);
    };
    let prs = [item.merged_prs.as_slice(), std::slice::from_ref(pr)].concat();
    let description = prs_description(&prs);
    if item.worker_pane.is_none() {
        return Ok(
            db::update_merged_item(c, item.id, CONFLICT_TITLE, &description, &prs)?
                .then(|| (item.id, conflict_brief(&prs))),
        );
    }
    if !db::update_started_merged_item(c, item.id, CONFLICT_TITLE, &description, &prs)? {
        return Ok(None);
    }
    db::add_pending_message(
        c,
        item.id,
        &conflict_joined(pr, item.pr_number.unwrap_or(pr.number)),
        true,
    )?;
    Ok(Some((item.id, conflict_brief(&prs))))
}

/// Conflicting pull request `pr` in `folder` of project `project`, with what its worker needs to know: its working tree
/// when it joins a running worker (`joining_tree`), and whether the item that opened it waits for the user to merge.
pub(super) fn conflict_pr(
    app: &AppHandle,
    project: &str,
    folder: &str,
    pr: db::MergedPr,
) -> Result<db::MergedPr, String> {
    let waits_for_user = with_db(&app.state::<Db>(), |c| {
        db::pr_waits_for_user(c, folder, pr.number)
    })?;
    Ok(db::MergedPr {
        worktree: joining_tree(app, project, folder, &pr)?,
        waits_for_user,
        ..pr
    })
}

/// The working tree of pull request `pr` (`pr_tree`) when it is to join the conflict item in `folder` of project
/// `project` whose worker is running, which is past `own_trees`; None otherwise: a queued item finds its trees when it
/// starts.
pub(super) fn joining_tree(
    app: &AppHandle,
    project: &str,
    folder: &str,
    pr: &db::MergedPr,
) -> Result<Option<String>, String> {
    let items = with_db(&app.state::<Db>(), |c| db::queue_items(c, project))?;
    match open_conflict(&items, folder) {
        Some(item) if item.worker_pane.is_some() => pr_tree(app, folder, pr, item.id),
        _ => Ok(None),
    }
}

pub(super) const CONFLICT_JOINED: &str =
    prompts::text(include_str!("../../../prompts/messages/conflict-joined.md"));

/// The message telling a conflict item's running worker that pull request `pr` joined its item, which reports with
/// pull request `first`.
pub(super) fn conflict_joined(pr: &db::MergedPr, first: i64) -> String {
    let tree = match &pr.worktree {
        Some(w) => format!("in its own working tree `{w}`"),
        None => format!("with no working tree of its own: resolve it in your working tree, after `git checkout --detach origin/{}`", pr.branch),
    };
    let base = if pr.note.is_empty() {
        String::new()
    } else {
        format!(", base branch `{}`", pr.note)
    };
    let number = pr.number.to_string();
    let first = first.to_string();
    prompts::fill(
        CONFLICT_JOINED,
        &[
            ("number", &number),
            ("title", &pr.title),
            ("branch", &pr.branch),
            ("base", &base),
            ("tree", &tree),
            ("waits", waits(pr)),
            ("first", &first),
        ],
    )
}

/// The title of every `conflict` item, whatever pull requests it covers.
pub(super) const CONFLICT_TITLE: &str = "Resolve conflicts";

/// The description of a `conflict` item resolving the conflicts of `prs`: their numbers and titles on one line.
pub(super) fn prs_description(prs: &[db::MergedPr]) -> String {
    match prs {
        [pr] => format!("Pull request #{}: {}", pr.number, pr.title),
        _ => format!(
            "Pull requests {}: {}",
            prs.iter()
                .map(|p| format!("#{}", p.number))
                .collect::<Vec<_>>()
                .join(", "),
            prs.iter()
                .map(|p| p.title.as_str())
                .collect::<Vec<_>>()
                .join("; ")
        ),
    }
}

/// Whether item `i` is about pull request `number` in `folder`: its own, or one of those a combined clean-up covers.
pub(super) fn covers(i: &QueueItem, folder: &str, number: i64) -> bool {
    i.pr_folder.as_deref() == Some(folder)
        && (i.pr_number == Some(number) || i.merged_prs.iter().any(|p| p.number == number))
}
