//! Announcing new Harness commands to running agents.

use super::*;

/// A database with a project and, in order: a conversation and two workers (one waiting on checks) whose agents run, a
/// conversation with no pane yet, a queued item, and an ended conversation. Returns it and the running items' ids.
fn announce_db() -> (rusqlite::Connection, Vec<i64>) {
    let (c, projects) = projects_db(&["p"]);
    let p = &projects[0];
    let add = |state: &str, pane: Option<&str>| {
        let id = db::add_conversation(&c, p, "text", &[], "").unwrap().id;
        c.execute(
            "UPDATE queue_items SET state = ?2, worker_pane = ?3 WHERE id = ?1",
            rusqlite::params![id, state, pane],
        )
        .unwrap();
        id
    };
    let running = vec![
        add("talking", Some("%1")),
        add("working", Some("%2")),
        add("checks", Some("json:queue-3")),
    ];
    add("talking", None);
    add("queued", None);
    let ended = add("talking", Some("%4"));
    db::archive_queue_item(&c, ended, false).unwrap();
    (c, running)
}

/// The names `HARNESS_COMMANDS` gives, but for `left_out`.
fn names_but(left_out: &str) -> Vec<&'static str> {
    crate::HARNESS_COMMANDS
        .iter()
        .map(|c| c.name)
        .filter(|n| *n != left_out)
        .collect()
}

fn all_names() -> Vec<String> {
    crate::HARNESS_COMMANDS
        .iter()
        .map(|c| c.name.to_string())
        .collect()
}

#[test]
fn a_new_command_is_announced_once_to_every_running_agent() {
    let (c, running) = announce_db();
    crate::update::set_announced_commands(&c, &names_but("item tick")).unwrap();
    announce_commands(&c, crate::HARNESS_COMMANDS).unwrap();
    let messages = db::pending_messages(&c).unwrap();
    assert_eq!(
        messages.iter().map(|m| m.item_id).collect::<Vec<_>>(),
        running
    );
    for m in &messages {
        assert!(m.harness);
        assert!(
            m.text.contains(
                "- `harness-command item tick <number> \"<box text>\"`: Tick the one box"
            ),
            "{}",
            m.text
        );
        assert!(!m.text.contains("queue add"), "{}", m.text);
        assert!(!m.text.contains("{{"), "{}", m.text);
    }
    assert_eq!(
        crate::update::announced_commands(&c).unwrap(),
        Some(all_names())
    );
}

#[test]
fn a_second_run_announces_nothing() {
    let (c, _) = announce_db();
    crate::update::set_announced_commands(&c, &names_but("item tick")).unwrap();
    announce_commands(&c, crate::HARNESS_COMMANDS).unwrap();
    let first = db::pending_messages(&c).unwrap().len();
    announce_commands(&c, crate::HARNESS_COMMANDS).unwrap();
    assert_eq!(db::pending_messages(&c).unwrap().len(), first);
}

#[test]
fn a_first_run_only_records_the_commands() {
    let (c, _) = announce_db();
    assert_eq!(crate::update::announced_commands(&c).unwrap(), None);
    announce_commands(&c, crate::HARNESS_COMMANDS).unwrap();
    assert_eq!(db::pending_messages(&c).unwrap(), []);
    assert_eq!(
        crate::update::announced_commands(&c).unwrap(),
        Some(all_names())
    );
}

#[test]
fn a_command_a_downgrade_took_away_is_dropped_from_the_record_and_announced_again() {
    let (c, running) = announce_db();
    // The downgraded version had no `item tick`, but had a command this one has not.
    crate::update::set_announced_commands(&c, &[names_but("item tick"), vec!["gone"]].concat())
        .unwrap();
    announce_commands(&c, crate::HARNESS_COMMANDS).unwrap();
    assert_eq!(db::pending_messages(&c).unwrap().len(), running.len());
    assert_eq!(
        crate::update::announced_commands(&c).unwrap(),
        Some(all_names())
    );
}

#[test]
fn announcing_reports_a_database_it_cannot_read() {
    let c = rusqlite::Connection::open_in_memory().unwrap();
    assert!(announce_commands(&c, crate::HARNESS_COMMANDS).is_err());
}
