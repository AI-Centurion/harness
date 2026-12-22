use std::sync::mpsc;

use super::*;

/// A listener that records what it gets.
fn recorder() -> (Listener, mpsc::Receiver<Event>) {
    let (seen, events) = mpsc::channel();
    (Box::new(move |event| seen.send(event).unwrap()), events)
}

#[test]
fn each_kind_number_from_swift_has_its_event() {
    assert_eq!(event(0, String::new()), Some(Event::Started));
    assert_eq!(
        event(1, "hello".into()),
        Some(Event::Text {
            text: "hello".into()
        })
    );
    assert_eq!(
        event(2, "not-allowed".into()),
        Some(Event::Error {
            error: "not-allowed".into()
        })
    );
    assert_eq!(event(3, String::new()), Some(Event::Ended));
    assert_eq!(event(4, String::new()), None);
    assert_eq!(event(-1, String::new()), None);
}

#[test]
fn events_reach_the_page_tagged_with_their_kind() {
    let json = |e: Event| serde_json::to_string(&e).unwrap();
    assert_eq!(json(Event::Started), r#"{"kind":"started"}"#);
    assert_eq!(
        json(Event::Text { text: "hi".into() }),
        r#"{"kind":"text","text":"hi"}"#
    );
    assert_eq!(
        json(Event::Error {
            error: "audio-capture".into()
        }),
        r#"{"kind":"error","error":"audio-capture"}"#
    );
    assert_eq!(json(Event::Ended), r#"{"kind":"ended"}"#);
}

#[test]
fn a_session_gets_its_own_events_until_it_ends() {
    let mut listeners = HashMap::new();
    let (first, first_events) = recorder();
    let (second, second_events) = recorder();
    listeners.insert(1, first);
    listeners.insert(2, second);
    deliver(&mut listeners, 1, Event::Started);
    deliver(&mut listeners, 2, Event::Text { text: "two".into() });
    deliver(&mut listeners, 1, Event::Ended);
    // Nothing reaches a session after it ended, or one that never started.
    deliver(
        &mut listeners,
        1,
        Event::Text {
            text: "late".into(),
        },
    );
    deliver(&mut listeners, 3, Event::Started);
    assert_eq!(
        first_events.try_iter().collect::<Vec<_>>(),
        [Event::Started, Event::Ended]
    );
    assert_eq!(
        second_events.try_iter().collect::<Vec<_>>(),
        [Event::Text { text: "two".into() }]
    );
    assert_eq!(listeners.keys().collect::<Vec<_>>(), [&2]);
}

#[cfg(not(target_os = "macos"))]
#[test]
fn starting_where_there_is_no_dictation_says_so_and_keeps_no_listener() {
    assert_eq!(start(77, "en-GB", |_| {}), Err(UNSUPPORTED.to_string()));
    assert!(!LISTENERS.lock().unwrap().contains_key(&77));
}
