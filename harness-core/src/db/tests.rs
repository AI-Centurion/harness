use super::*;

mod summary_lines;
mod issue_links;
mod jira_projects;
mod verdicts;
mod queue_states;
mod triage;
mod archive;
mod metrics;
mod finishing;
mod queue_rows;
mod projects;
mod dependabot_overrides;
mod hidden_projects;
mod system_runs;
mod worker_state;
mod migrations;
mod harness_items;
mod runner_servers;
mod servers;
mod global_days;
mod merged_prs;
mod quality;
mod comment_threads;
mod slack;
mod slack_read;
mod agent_prs;
mod bundles;
mod open;
mod timers;
mod github_timers;
mod command_runs;
mod github_runs;
mod settings;
mod merge_requests;
mod pr_comments;

/// Reads item `id` through `to_queue_item`, archived or not.
fn read_item(conn: &Connection, id: i64) -> rusqlite::Result<QueueItem> {
    conn.query_row(&format!("SELECT {QUEUE_COLUMNS} FROM queue_items WHERE id = ?1"), [id], to_queue_item)
}
