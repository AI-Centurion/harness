use super::*;
use crate::db::{self, QueueItem};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::Instant;

mod announce;
mod automerge_ask;
mod blocked;
mod branch_agent;
mod bundles;
mod conflict_items;
mod conflicts;
mod conversation_move;
mod conversations;
mod delivery;
mod disk;
mod full_limits;
mod github_runs;
mod issue_sync;
mod judge;
mod limits;
mod memory_gate;
mod merge_ready;
mod pr_outcome;
mod prompt_diff;
mod quality_items;
mod repo_copies;
mod report;
mod server_upkeep;
mod slots;
mod start_worker;
mod terminal_switch;
mod to_start;
mod triage;
mod triage_message;
mod triage_move;
mod triage_nest;
mod waits;
mod worker_files;

fn item(id: i64, project: &str, state: &str) -> QueueItem {
    QueueItem {
        id,
        project_id: project.into(),
        position: id,
        state: state.into(),
        text: String::new(),
        images: vec![],
        description: None,
        persona: None,
        model: None,
        model_reason: None,
        size: None,
        overlaps: vec![],
        note: None,
        triager_session_id: None,
        error: None,
        created_at: String::new(),
        updated_at: String::new(),
        worker_pane: None,
        worker_session_id: None,
        branch: None,
        worktree: None,
        attempts: 0,
        worker_report: None,
        kind: None,
        pr_number: None,
        pr_url: None,
        category: None,
        pr_folder: None,
        checks_head: None,
        pr_failure: None,
        added_by: None,
        overnight: false,
        paused: false,
        agent_number: None,
        taken_tree: None,
        agent_name: None,
        no_automerge: false,
        fixed_model: None,
        automerge: false,
        automerge_reason: None,
        brief_edited: false,
        merged_prs: vec![],
        archived_at: None,
        deleted: false,
        mode: None,
        group_id: None,
        parent_id: None,
        spawn_type: None,
        spawn_kind: None,
        lead_id: None,
        agent_kind: None,
        role: None,
        issue_url: None,
        jira_url: None,
        issue_error: None,
        agent_folder: None,
        name: None,
        agent_written: false,
        waiting: None,
        waiting_since: None,
        step: None,
        starting: false,
        agent_working: false,
        agent_asking: false,
        agent_compacting: false,
        agent_blocked: None,
        agent_asked: None,
        agent_tokens: None,
        agent_context_window: None,
        deklonk: None,
        production: None,
        clarify: Vec::new(),
    }
}

fn overnight(id: i64, project: &str, state: &str) -> QueueItem {
    QueueItem {
        overnight: true,
        ..item(id, project, state)
    }
}

fn merged(number: i64, branch: &str) -> db::MergedPr {
    db::MergedPr {
        number,
        title: format!("Title {number}"),
        branch: branch.to_string(),
        note: String::new(),
        into_branch: None,
        worktree: None,
        waits_for_user: false,
    }
}

fn conflicting(number: i64, branch: &str) -> db::MergedPr {
    db::MergedPr {
        note: "main".into(),
        ..merged(number, branch)
    }
}

/// An in-memory database with a conflict item for pull request #1 (branch `b1`) in `/r`, in state `state`, with
/// worker pane `pane`; returns it, the item's id and the project's items.
fn conflict_db(state: &str, pane: Option<&str>) -> (rusqlite::Connection, i64, Vec<QueueItem>) {
    let (c, p) = projects_db(&["A"]);
    let first = conflicting(1, "b1");
    let description = prs_description(std::slice::from_ref(&first));
    let n = db::NewFinishing {
        project: &p[0],
        position: 1,
        kind: "conflict",
        text: CONFLICT_TITLE,
        description: &description,
        model: "opus",
        branch: Some("b1"),
        worktree: None,
        number: 1,
        folder: "/r",
        triager: None,
        merged: Some(&first),
    };
    let id = db::add_finishing_item(&c, &n).unwrap();
    c.execute(
        "UPDATE queue_items SET state = ?2, worker_pane = ?3 WHERE id = ?1",
        rusqlite::params![id, state, pane],
    )
    .unwrap();
    let items = db::queue_items(&c, &p[0]).unwrap();
    (c, id, items)
}

/// An in-memory database with projects named `names`, in that order in the sidebar; returns it and their ids.
fn projects_db(names: &[&str]) -> (rusqlite::Connection, Vec<String>) {
    let c = db::open(":memory:").unwrap();
    // A new project goes first, so the last name is created first.
    let mut ids: Vec<String> = names
        .iter()
        .rev()
        .map(|n| db::create_project(&c, n).unwrap().id)
        .collect();
    ids.reverse();
    (c, ids)
}

/// Adds an item in state `state` to project `project`'s queue.
fn add_item(c: &rusqlite::Connection, project: &str, state: &str) -> i64 {
    let id = db::add_queue_item(c, project, "work", &[], "s", false)
        .unwrap()
        .id;
    c.execute(
        "UPDATE queue_items SET state = ?2 WHERE id = ?1",
        rusqlite::params![id, state],
    )
    .unwrap();
    id
}

/// A project waits for `name`, which has `n` items left.
fn waits(name: &str, n: usize) -> Result<Option<Ahead>, String> {
    Ok(Some(Ahead::Waits(name.to_string(), n)))
}

#[test]
fn a_conversation_runs_as_chat_unless_it_is_the_issue_reporter() {
    assert_eq!(conversation_persona(None), CONVERSATION_PERSONA);
    assert_eq!(
        conversation_persona(Some("researcher")),
        CONVERSATION_PERSONA
    );
    assert_eq!(
        conversation_persona(Some(personas::JUDGE)),
        CONVERSATION_PERSONA
    );
    assert_eq!(
        conversation_persona(Some(personas::ISSUE_REPORTER)),
        personas::ISSUE_REPORTER
    );
}

#[test]
fn the_issue_report_opener_names_the_version_and_the_source_copy_or_why_it_is_missing() {
    let data = Path::new("/data");
    assert_eq!(harness_source(data), Path::new("/data/harness-source"));
    let start = "I want to report a bug or ask for a feature in Harness. I run Harness 1.2.3.";
    assert_eq!(
        issue_report_opener("1.2.3", Ok(&harness_source(data))),
        format!("{start} Harness's source is at /data/harness-source.")
    );
    assert_eq!(
        issue_report_opener("1.2.3", Err("offline")),
        format!("{start} Harness's source isn't available: offline")
    );
}
