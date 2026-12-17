//! Which items still have an agent, whose own servers keep running.

use super::*;

#[test]
fn an_item_has_an_agent_while_its_pane_is_live() {
    let mut working = item(1, "p", "working");
    working.worker_pane = Some("%1".into());
    let mut gone = item(2, "p", "working");
    gone.worker_pane = Some("%2".into());
    let items = [working, gone, item(3, "p", "queued")];
    let live = HashSet::from(["%1".to_string()]);
    assert!(has_agent(&items, &live, 1));
    assert!(!has_agent(&items, &live, 2));
    assert!(!has_agent(&items, &live, 3));
    assert!(!has_agent(&items, &live, 4));
}

#[test]
fn a_conversation_starting_again_keeps_its_agent() {
    let items = [item(9001, "p", "talking")];
    STARTING_TALKS.lock().unwrap().insert(9001);
    let kept = has_agent(&items, &HashSet::new(), 9001);
    STARTING_TALKS.lock().unwrap().remove(&9001);
    assert!(kept);
}
