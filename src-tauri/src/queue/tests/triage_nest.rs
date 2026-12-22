//! The tickets a triager may nest an item under.

use super::*;

fn ids(items: &[&QueueItem]) -> Vec<i64> {
    items.iter().map(|i| i.id).collect()
}

#[test]
fn candidates_are_the_projects_todo_tickets_nested_under_nothing_with_room() {
    let me = item(1, "p", "triaging");
    let mut items = vec![
        me.clone(),
        item(2, "p", "queued"),
        item(3, "p", "working"),
        item(4, "q", "queued"),
        QueueItem {
            lead_id: Some(2),
            ..item(5, "p", "queued")
        },
        QueueItem {
            kind: Some("checks".into()),
            ..item(6, "p", "queued")
        },
        QueueItem {
            overnight: true,
            ..item(7, "p", "hold")
        },
    ];
    assert_eq!(ids(&nest_candidates(&items, &me)), [2, 7]);
    // Ticket 2's bundle is full once four tickets are nested under it.
    items.extend((8..11).map(|id| QueueItem {
        lead_id: Some(2),
        ..item(id, "p", "queued")
    }));
    assert_eq!(ids(&nest_candidates(&items, &me)), [7]);
}

#[test]
fn the_nest_section_lists_each_candidate_by_id_and_title() {
    assert_eq!(nest_section(&[]), "");
    let a = QueueItem {
        description: Some("Fix login".into()),
        ..item(2, "p", "queued")
    };
    let b = QueueItem {
        text: "Add a button\nmore".into(),
        ..item(3, "p", "triaging")
    };
    let want = "\nThe project's tickets in Todo and Overnight, which nest_under may name (id: title):\n- 2: Fix login\n- 3: Add a button\n";
    assert_eq!(nest_section(&[&a, &b]), want);
}
