//! The branch a conversation works on, recorded on its row so the pull request it opens counts as its project's
//! (prHere.ts `makePrHere`).

use super::*;

/// Records on conversation `item` the branch checked out in the working tree it took (`harness worktree`), when that
/// is not the default branch and differs from the one recorded. A conversation without a tree of its own works in its
/// project's folder, whose branch is not its own, so nothing is recorded for it.
pub(super) fn note_conversation_branch(app: &AppHandle, item: &QueueItem) -> Result<(), String> {
    let Some(tree) = item.worktree.as_deref() else {
        return Ok(());
    };
    let Some(branch) =
        crate::git::feature_branch(Path::new(tree)).filter(|b| item.branch.as_deref() != Some(b))
    else {
        return Ok(());
    };
    with_db(&app.state::<Db>(), |c| db::set_branch(c, item.id, &branch))
}
