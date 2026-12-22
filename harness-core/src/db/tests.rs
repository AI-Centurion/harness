use super::*;

mod agent_prs;
mod archive;
mod bundles;
mod command_runs;
mod finishing;
mod github_runs;
mod global_days;
mod harness_items;
mod hidden_projects;
mod issue_links;
mod merged_prs;
mod metrics;
mod migrations;
mod open;
mod projects;
mod quality;
mod queue_rows;
mod queue_states;
mod servers;
mod slack;
mod summary_lines;
mod system_runs;
mod timers;
mod triage;
mod verdicts;
mod worker_state;

/// Reads item `id` through `to_queue_item`, archived or not.
fn read_item(conn: &Connection, id: i64) -> rusqlite::Result<QueueItem> {
    conn.query_row(
        &format!("SELECT {QUEUE_COLUMNS} FROM queue_items WHERE id = ?1"),
        [id],
        to_queue_item,
    )
}
