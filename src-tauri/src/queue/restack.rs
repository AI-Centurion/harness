//! Once a bundle's lead merged, the pull requests stacked on its branch move onto the branch it merged into. Only
//! nested tickets whose worker started before bundles shared their lead's pull request have such a pull request.

use super::*;

/// When lead `lead`'s pull request `pr`, read in `folder`, has merged: each pull request of its own that a ticket
/// nested under it has gets that pull request's base as its own, and GitHub merges that branch into its branch. An Err (changing a base)
/// leaves the lead unarchived, so the next check tries again; a branch GitHub cannot update keeps its conflict for
/// the user.
pub(super) fn restack_bundle(app: &AppHandle, lead: &QueueItem, folder: &str, pr: &Value) -> Result<(), String> {
    let Some(base) = pr["baseRefName"].as_str().filter(|_| pr["state"] == "MERGED") else { return Ok(()) };
    let nested = with_db(&app.state::<Db>(), |c| db::nested_items(c, lead.id))?;
    for number in nested.iter().filter(|n| !shares_pr(n, lead)).filter_map(|n| n.pr_number) {
        crate::git::run("gh", Path::new(folder), &["pr", "edit", &number.to_string(), "--base", base])?;
        if let Err(e) = crate::git::update_pull_request_branch(Path::new(folder), number as u32) {
            eprintln!("queue: item {}: could not merge {base} into pull request #{number}: {e}", lead.id);
        }
    }
    Ok(())
}
