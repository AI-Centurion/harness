//! Reading a queue item from its row.

use super::*;

pub(super) const QUEUE_COLUMNS: &str = "id, project_id, position, state, text, images, description, persona, model, model_reason, size, overlaps, note, triager_session_id, error, created_at, updated_at, worker_pane, worker_session_id, branch, worktree, attempts, worker_report, kind, pr_number, pr_url, pr_folder, checks_head, pr_failure, category, added_by, overnight, merged_prs, archived_at, deleted, mode, group_id, parent_id, spawn_type, spawn_kind, agent_kind, agent_folder, name, agent_written, waiting, waiting_since, clarify, paused, agent_number, taken_tree, agent_name, no_automerge, fixed_model, automerge, automerge_reason, brief_edited, production, lead_id, role, issue_url, jira_url, issue_error, github_blocker, EXISTS (SELECT 1 FROM queue_events WHERE item_id = queue_items.id AND kind = 'working') AS worker_started, EXISTS (SELECT 1 FROM queue_events WHERE item_id = queue_items.id AND kind = 'pr_merged' AND detail = CAST(pr_number AS TEXT)) AS pr_merged, (SELECT json_group_array(b.branch ORDER BY b.rowid) FROM queue_item_branches b WHERE b.item_id = queue_items.id AND b.branch IS NOT queue_items.branch) AS earlier_branches, merge_requested, automerge_stop_reason";

/// Reads the columns in `QUEUE_COLUMNS` order, so a row with a bad column fails on the first one.
pub(super) fn to_queue_item(r: &Row) -> rusqlite::Result<QueueItem> {
    let mut item = QueueItem::default();
    read_request(r, &mut item)?;
    read_triage(r, &mut item)?;
    read_worker(r, &mut item)?;
    read_pull_request(r, &mut item)?;
    read_archive(r, &mut item)?;
    read_lineage(r, &mut item)?;
    read_status(r, &mut item)?;
    read_automerge(r, &mut item)?;
    read_issue_links(r, &mut item)?;
    item.github_blocker = r.get(62)?;
    item.worker_started = r.get(63)?;
    item.pr_merged = r.get(64)?;
    item.earlier_branches = serde_json::from_str(&r.get::<_, String>(65)?).unwrap_or_default();
    item.merge_requested = r.get(66)?;
    item.automerge_stop_reason = r.get(67)?;
    item.merge_without_user_reason = crate::queue::merge_without_user_reason(&item);
    Ok(item)
}

/// Columns 0 to 5: what the user asked for, and where it sits in the queue.
pub(super) fn read_request(r: &Row, item: &mut QueueItem) -> rusqlite::Result<()> {
    item.id = r.get(0)?;
    item.project_id = r.get(1)?;
    item.position = r.get(2)?;
    item.state = r.get(3)?;
    item.text = r.get(4)?;
    item.images = serde_json::from_str(&r.get::<_, String>(5)?).unwrap_or_default();
    Ok(())
}

/// Columns 6 to 14: the brief and choices the triager wrote. Column 11, `overlaps`, is no longer read.
pub(super) fn read_triage(r: &Row, item: &mut QueueItem) -> rusqlite::Result<()> {
    item.description = r.get(6)?;
    item.persona = r.get(7)?;
    item.model = r.get(8)?;
    item.model_reason = r.get(9)?;
    item.size = r.get(10)?;
    item.note = r.get(12)?;
    item.triager_session_id = r.get(13)?;
    item.error = r.get(14)?;
    Ok(())
}

/// Columns 15 to 22: the item's times and the worker it was given.
pub(super) fn read_worker(r: &Row, item: &mut QueueItem) -> rusqlite::Result<()> {
    item.created_at = r.get(15)?;
    item.updated_at = r.get(16)?;
    item.worker_pane = r.get(17)?;
    item.worker_session_id = r.get(18)?;
    item.branch = r.get(19)?;
    item.worktree = r.get(20)?;
    item.attempts = r.get(21)?;
    item.worker_report = r.get(22)?;
    Ok(())
}

/// Columns 23 to 30: the item's pull request, its category, and the conversation that added it.
pub(super) fn read_pull_request(r: &Row, item: &mut QueueItem) -> rusqlite::Result<()> {
    item.kind = r.get(23)?;
    item.pr_number = r.get(24)?;
    item.pr_url = r.get(25)?;
    item.pr_folder = r.get(26)?;
    item.checks_head = r.get(27)?;
    item.pr_failure = r.get(28)?;
    item.category = r.get(29)?;
    item.added_by = r.get(30)?;
    Ok(())
}

/// Columns 31 to 35: the overnight switch, the pull requests it cleans up after, and whether and how it left the queue.
pub(super) fn read_archive(r: &Row, item: &mut QueueItem) -> rusqlite::Result<()> {
    item.overnight = r.get(31)?;
    item.merged_prs = r.get::<_, Option<String>>(32)?.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    item.archived_at = r.get(33)?;
    item.deleted = r.get(34)?;
    item.mode = r.get(35)?;
    Ok(())
}

/// Columns 36 to 42: the group and parent it was spawned from, its agent, and its name.
pub(super) fn read_lineage(r: &Row, item: &mut QueueItem) -> rusqlite::Result<()> {
    item.group_id = r.get(36)?;
    item.parent_id = r.get(37)?;
    item.spawn_type = r.get(38)?;
    item.spawn_kind = r.get(39)?;
    item.agent_kind = r.get(40)?;
    item.agent_folder = r.get(41)?;
    item.name = r.get(42)?;
    Ok(())
}

/// Columns 43 to 52: who wrote it, why it waits, the triager's open questions, its pause and worker number, the
/// working tree taken from it, its agent's name, and what was fixed when it was added.
pub(super) fn read_status(r: &Row, item: &mut QueueItem) -> rusqlite::Result<()> {
    item.agent_written = r.get(43)?;
    item.waiting = r.get(44)?;
    item.waiting_since = r.get(45)?;
    item.clarify = r.get::<_, Option<String>>(46)?.and_then(|s| serde_json::from_str(&s).ok()).map(|v| crate::sessions::Ask::list(&v)).unwrap_or_default();
    item.paused = r.get(47)?;
    item.agent_number = r.get(48)?;
    item.taken_tree = r.get(49)?;
    item.agent_name = r.get(50)?;
    item.no_automerge = r.get(51)?;
    item.fixed_model = r.get(52)?;
    Ok(())
}

/// Columns 53 to 57: whether the triager judged it safe to merge by itself and why, whether the user edited its brief
/// since, whether its project was in Production when it was added, and the ticket it is nested under; and column 58,
/// which helper agent it is.
pub(super) fn read_automerge(r: &Row, item: &mut QueueItem) -> rusqlite::Result<()> {
    item.automerge = r.get(53)?;
    item.automerge_reason = r.get(54)?;
    item.brief_edited = r.get(55)?;
    item.production = r.get(56)?;
    item.lead_id = r.get(57)?;
    item.role = r.get(58)?;
    Ok(())
}

/// Columns 59 to 61: the GitHub or Jira issue the item was made from, and why it could not be closed.
pub(super) fn read_issue_links(r: &Row, item: &mut QueueItem) -> rusqlite::Result<()> {
    item.issue_url = r.get(59)?;
    item.jira_url = r.get(60)?;
    item.issue_error = r.get(61)?;
    Ok(())
}
