//! Which items still have an agent, whose own servers keep running, and when the server folders are swept.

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

#[test]
fn an_archived_item_or_one_after_a_restart_has_no_agent() {
    let live = HashSet::from(["%9".to_string()]);
    assert!(!has_agent(&[], &live, 9002));
    let mut talking = item(9003, "p", "talking");
    talking.worker_pane = Some("%9".into());
    assert!(!has_agent(&[talking], &HashSet::new(), 9003));
}

#[test]
fn folders_are_swept_on_the_first_step_and_then_every_ten_minutes() {
    let start = std::time::Instant::now();
    let mut last = None;
    assert!(sweep_due(&mut last, start));
    assert!(!sweep_due(&mut last, start + SWEEP_EVERY / 2));
    assert!(sweep_due(&mut last, start + SWEEP_EVERY));
    assert!(!sweep_due(&mut last, start + SWEEP_EVERY + SWEEP_EVERY / 2));
}
