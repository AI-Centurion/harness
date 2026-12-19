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
    // Archived items are not in the queue's list; after a restart no conversation is starting or switching.
    let mut archived_pane = item(9002, "p", "talking");
    archived_pane.worker_pane = Some("%9".into());
    assert!(!has_agent(&[], &HashSet::from(["%9".to_string()]), 9002));
    assert!(!has_agent(&[archived_pane], &HashSet::new(), 9002));
}

#[test]
fn folders_are_swept_on_the_first_step_and_then_every_ten_minutes() {
    let mut last = None;
    let start = Instant::now();
    assert!(sweep_due(&mut last, start));
    assert!(!sweep_due(&mut last, start + Duration::from_secs(60)));
    assert!(sweep_due(&mut last, start + SWEEP_EVERY));
    assert_eq!(last, Some(start + SWEEP_EVERY));
}
