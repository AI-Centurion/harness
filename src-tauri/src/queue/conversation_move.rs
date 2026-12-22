//! Carrying out `harness conversation move` (harness-core cli/conversation_move.rs): a new conversation in the target
//! project, started with a message that points it at the old one's transcript and branch, then the old one's end.

use super::*;

/// A branch the moving conversation had in progress, and its pull request when the conversation recorded one.
#[derive(Debug, PartialEq)]
pub(super) struct BranchInProgress {
    pub branch: String,
    pub pr: Option<String>,
}

/// Carries out each move a conversation asked for, then forgets it. A move that fails is reported in the conversation,
/// which keeps running; one whose conversation has ended is dropped.
pub(super) fn carry_moves(app: &AppHandle) -> Result<(), String> {
    let db = app.state::<Db>();
    for pending in with_db(&db, db::pending_moves)? {
        if let Err(e) = carry_move(app, &pending) {
            eprintln!(
                "queue: conversation {}: could not move it: {e}",
                pending.item_id
            );
            let text =
                format!("Harness could not move this conversation to the other project: {e}");
            with_db(&db, |c| {
                db::add_pending_message(c, pending.item_id, &text, true)
            })?;
        }
        with_db(&db, |c| db::remove_pending_move(c, pending.item_id))?;
    }
    Ok(())
}

/// Starts the conversation that picks up from `pending`'s, on the same model and persona, then ends the old one.
fn carry_move(app: &AppHandle, pending: &db::PendingMove) -> Result<(), String> {
    let db = app.state::<Db>();
    let Some(item) = with_db(&db, |c| db::queue_item(c, pending.item_id))
        .ok()
        .filter(|i| i.state == "talking")
    else {
        return Ok(());
    };
    let projects = with_db(&db, |c| db::list_projects(c, false))?;
    let from = projects
        .iter()
        .find(|p| p.id == item.project_id)
        .map_or("another project", |p| p.name.as_str());
    let session =
        transcript_path(app, &item).ok_or("its Claude session file could not be found")?;
    let transcript = write_transcript(&data_dir(app)?, item.id, &session)?;
    let text = handoff_message(from, &transcript, &session, &branches_in_progress(&item));
    let model = tmux::MODELS
        .iter()
        .position(|x| Some(*x) == item.model.as_deref())
        .unwrap_or(0);
    begin(
        app,
        &pending.project_id,
        &text,
        &[],
        model,
        conversation_persona(item.persona.as_deref()),
    )?;
    crate::commands::terminals::end_conversation(app, &item)
}

/// Writes the user's and the agent's messages in the session file `session` (`sessions::conversation_text`) to
/// `conversation-moves/<id>.md` under the app's data folder `data`, and returns its path.
pub(super) fn write_transcript(data: &Path, id: i64, session: &Path) -> Result<PathBuf, String> {
    let jsonl = std::fs::read_to_string(session)
        .map_err(|e| format!("could not read {}: {e}", session.display()))?;
    let dir = data.join("conversation-moves");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(format!("{id}.md"));
    std::fs::write(&path, sessions::conversation_text(&jsonl) + "\n")
        .map_err(|e| format!("could not write {}: {e}", path.display()))?;
    Ok(path)
}

/// The branch conversation `item` works on: the one checked out in the tree it took (`harness worktree`), else the one
/// recorded on it; with its pull request when it recorded one.
fn branches_in_progress(item: &QueueItem) -> Vec<BranchInProgress> {
    let checked_out = item
        .worktree
        .as_deref()
        .and_then(|t| crate::git::feature_branch(Path::new(t)));
    checked_out
        .or_else(|| item.branch.clone())
        .map(|branch| BranchInProgress {
            branch,
            pr: item.pr_url.clone(),
        })
        .into_iter()
        .collect()
}

/// The first message of a conversation that picks up from one in project `from`, whose messages are in `transcript`
/// and whose whole session file is `session`, with the branches it had in progress.
pub(super) fn handoff_message(
    from: &str,
    transcript: &Path,
    session: &Path,
    branches: &[BranchInProgress],
) -> String {
    let mut text = format!(
        "This conversation continues one that ran in project {from}; Harness moved it here.\n\n\
         To get up to speed, read the previous conversation: its user and agent messages, without tool calls, are in {}.\n\
         If you need more, the full Claude session file, with every tool call and its output, is {}.",
        transcript.display(),
        session.display()
    );
    if branches.is_empty() {
        text.push_str("\n\nIt had no branch in progress.");
        return text;
    }
    text.push_str("\n\nBranches it had in progress; run the command shown to pick one up:");
    for b in branches {
        let pr =
            b.pr.as_deref()
                .map_or(String::new(), |pr| format!(" (pull request {pr})"));
        text.push_str(&format!(
            "\n- {}{pr}: `harness-command worktree {}`",
            b.branch, b.branch
        ));
    }
    text
}
