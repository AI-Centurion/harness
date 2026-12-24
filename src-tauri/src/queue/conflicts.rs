//! What a conflict item says of the pull requests it covers.

use super::*;

/// Conflicting pull request `pr` in `folder`, with whether the item that opened it leaves the merge to the user.
pub(super) fn conflict_pr(app: &AppHandle, folder: &str, pr: db::MergedPr) -> Result<db::MergedPr, String> {
    let waits_for_user = with_db(&app.state::<Db>(), |c| db::merge_left_to_user(c, folder, pr.number))?;
    Ok(db::MergedPr { waits_for_user, ..pr })
}

/// The title of every `conflict` item. Each covers one pull request; those saved by earlier versions may cover several.
pub(super) const CONFLICT_TITLE: &str = "Resolve conflicts";

/// The description of a `conflict` item resolving the conflicts of `prs`: their numbers and titles on one line.
pub(super) fn prs_description(prs: &[db::MergedPr]) -> String {
    match prs {
        [pr] => format!("Pull request #{}: {}", pr.number, pr.title),
        _ => format!(
            "Pull requests {}: {}",
            prs.iter().map(|p| format!("#{}", p.number)).collect::<Vec<_>>().join(", "),
            prs.iter().map(|p| p.title.as_str()).collect::<Vec<_>>().join("; ")
        ),
    }
}

/// Whether item `i` is about pull request `number` in `folder`: its own, or one of those a combined clean-up covers.
pub(super) fn covers(i: &QueueItem, folder: &str, number: i64) -> bool {
    i.pr_folder.as_deref() == Some(folder) && (i.pr_number == Some(number) || i.merged_prs.iter().any(|p| p.number == number))
}
