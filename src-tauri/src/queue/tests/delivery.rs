//! Delivering messages to agents.

use super::*;

#[test]
fn a_message_goes_to_a_running_conversation_whose_agent_is_live() {
    let live: HashSet<String> = ["%3".to_string()].into();
    let talk = QueueItem {
        worker_pane: Some("%3".into()),
        ..item(1, "p", "talking")
    };
    assert_eq!(
        delivery(Some(&talk), &live, false, false),
        Delivery::Post("%3")
    );
    assert_eq!(
        delivery(Some(&talk), &live, false, true),
        Delivery::Post("%3")
    );
}

#[test]
fn a_harness_message_goes_to_a_running_worker_whose_agent_is_live() {
    let live: HashSet<String> = ["%3".to_string()].into();
    for state in ["working", "checks"] {
        let worker = QueueItem {
            worker_pane: Some("%3".into()),
            ..item(1, "p", state)
        };
        assert_eq!(
            delivery(Some(&worker), &live, false, true),
            Delivery::Post("%3"),
            "{state}"
        );
    }
}

#[test]
fn a_message_waits_while_the_agent_starts_switches_or_is_not_live() {
    let live: HashSet<String> = ["%3".to_string()].into();
    let on = |state: &str, pane: Option<&str>| QueueItem {
        worker_pane: pane.map(Into::into),
        ..item(1, "p", state)
    };
    assert_eq!(
        delivery(Some(&on("talking", Some("%3"))), &live, true, false),
        Delivery::Wait
    );
    assert_eq!(
        delivery(
            Some(&on("talking", Some("json:queue-talk-1"))),
            &live,
            false,
            false
        ),
        Delivery::Wait
    );
    assert_eq!(
        delivery(Some(&on("talking", None)), &live, false, false),
        Delivery::Wait
    );
    assert_eq!(
        delivery(Some(&on("working", Some("%3"))), &live, true, true),
        Delivery::Wait
    );
    assert_eq!(
        delivery(Some(&on("working", Some("%9"))), &live, false, true),
        Delivery::Wait
    );
}

#[test]
fn a_message_for_a_missing_ended_or_other_item_is_dropped() {
    let live: HashSet<String> = ["%3".to_string()].into();
    let ended = QueueItem {
        worker_pane: Some("%3".into()),
        archived_at: Some("now".into()),
        ..item(1, "p", "talking")
    };
    let worker = QueueItem {
        worker_pane: Some("%3".into()),
        ..item(2, "p", "working")
    };
    let review = QueueItem {
        worker_pane: Some("%3".into()),
        ..item(3, "p", "review")
    };
    assert_eq!(delivery(None, &live, false, true), Delivery::Drop);
    assert_eq!(delivery(Some(&ended), &live, false, true), Delivery::Drop);
    assert_eq!(delivery(Some(&review), &live, false, true), Delivery::Drop);
    // A message Harness did not write is for conversations alone.
    assert_eq!(delivery(Some(&worker), &live, false, false), Delivery::Drop);
    // A worker whose pane is gone has ended.
    assert_eq!(
        delivery(
            Some(&QueueItem {
                worker_pane: None,
                ..worker
            }),
            &live,
            false,
            true
        ),
        Delivery::Drop
    );
}

#[test]
fn conversations_and_unended_workers_run_agents() {
    for (state, runs) in [
        ("talking", true),
        ("working", true),
        ("checks", true),
        ("review", false),
        ("queued", false),
        ("done", false),
    ] {
        assert_eq!(runs_agent(&item(1, "p", state)), runs, "{state}");
    }
    assert!(!runs_agent(&QueueItem {
        archived_at: Some("now".into()),
        ..item(1, "p", "talking")
    }));
}
