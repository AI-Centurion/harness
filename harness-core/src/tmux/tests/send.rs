//! Sending text and images to a pane.

use super::*;

#[test]
fn send_gives_a_json_agent_its_message_and_types_nothing() {
    let log = fake(|_| printed(""));
    assert_eq!(
        send("json:Not A Name", &[], "hi"),
        Err("This agent is no longer running.".into())
    );
    assert!(calls(&log).is_empty());
}

#[test]
fn send_refuses_a_pane_that_is_not_in_tmux() {
    let log = fake(|_| printed(""));
    assert_eq!(
        send("queue-item-3", &[], "hi"),
        Err("This session is not running in tmux.".into())
    );
    assert!(calls(&log).is_empty());
}

#[test]
fn send_pastes_the_text_then_presses_enter() {
    let log = fake(|_| printed(""));
    assert_eq!(send("%3", &[], "two\nlines"), Ok(()));
    assert_eq!(
        calls(&log),
        [
            "set-buffer -b harness-send -- two\nlines",
            "paste-buffer -p -d -b harness-send -t %3",
            "send-keys -t %3 Enter"
        ]
    );
}

#[test]
fn send_auto_pastes_the_horse_then_the_text() {
    let log = fake(|_| printed(""));
    assert_eq!(send_auto("%3", &[], "two\nlines"), Ok(()));
    assert_eq!(
        calls(&log),
        [
            "set-buffer -b harness-send -- 🐴 two\nlines",
            "paste-buffer -p -d -b harness-send -t %3",
            "send-keys -t %3 Enter"
        ]
    );
}

#[test]
fn send_with_no_text_only_presses_enter() {
    let log = fake(|_| printed(""));
    assert_eq!(send("%3", &[], ""), Ok(()));
    assert_eq!(calls(&log), ["send-keys -t %3 Enter"]);
}

#[test]
fn send_pastes_each_image_and_waits_for_its_marker_before_the_text() {
    // Two markers are on the screen before; the third shows on the second look after the paste.
    let mut screens = vec![
        "[Image #1] [Image #2]\n❯",
        "[Image #1] [Image #2]\n❯",
        "[Image #1] [Image #2]\n[Image #3]\n❯",
    ]
    .into_iter();
    let log = fake(move |line| {
        if line.starts_with("capture-pane") {
            printed(screens.next().unwrap())
        } else {
            printed("")
        }
    });
    assert_eq!(send("%3", &["/tmp/a.png".into()], "look"), Ok(()));
    assert_eq!(
        calls(&log),
        [
            "capture-pane -p -t %3",
            "set-buffer -b harness-send -- /tmp/a.png",
            "paste-buffer -p -d -b harness-send -t %3",
            "send-keys -t %3 -l  ",
            "capture-pane -p -t %3",
            "capture-pane -p -t %3",
            "set-buffer -b harness-send -- look",
            "paste-buffer -p -d -b harness-send -t %3",
            "send-keys -t %3 Enter",
        ]
    );
}

#[test]
fn send_pastes_every_image_before_looking_for_their_markers() {
    let mut screens = vec!["❯", "[Image #1]\n❯", "[Image #1]\n[Image #2]\n❯"].into_iter();
    let log = fake(move |line| {
        if line.starts_with("capture-pane") {
            printed(screens.next().unwrap())
        } else {
            printed("")
        }
    });
    assert_eq!(send("%3", &["/a.png".into(), "/b.png".into()], ""), Ok(()));
    let calls = calls(&log);
    assert_eq!(
        calls
            .iter()
            .filter(|c| c.starts_with("set-buffer"))
            .collect::<Vec<_>>(),
        [
            "set-buffer -b harness-send -- /a.png",
            "set-buffer -b harness-send -- /b.png"
        ]
    );
    assert_eq!(
        calls
            .iter()
            .filter(|c| c.starts_with("capture-pane"))
            .count(),
        3
    );
    assert_eq!(calls.last().unwrap(), "send-keys -t %3 Enter");
}

#[test]
fn paste_images_stops_waiting_when_no_marker_shows_in_time() {
    let log = fake(|line| {
        if line.starts_with("capture-pane") {
            printed("❯")
        } else {
            printed("")
        }
    });
    let marker_wait = std::time::Duration::from_millis(200);
    let started = std::time::Instant::now();
    assert_eq!(paste_images("%3", &["/a.png".into()], marker_wait), Ok(()));
    let took = started.elapsed();
    assert!(
        took >= marker_wait && took < std::time::Duration::from_secs(2),
        "{took:?}"
    );
    assert!(
        calls(&log)
            .iter()
            .filter(|c| c.starts_with("capture-pane"))
            .count()
            > 2,
        "the screen is read again while waiting"
    );
}

#[test]
fn send_stops_when_the_screen_cannot_be_read() {
    let log = fake(|line| {
        if line.starts_with("capture-pane") {
            ran(1, "", "")
        } else {
            printed("")
        }
    });
    assert_eq!(
        send("%3", &["/a.png".into()], "x"),
        Err("The terminal has closed.".into())
    );
    assert_eq!(calls(&log), ["capture-pane -p -t %3"]);
}

#[test]
fn send_stops_when_the_screen_cannot_be_read_while_waiting() {
    let mut screens = vec![printed("❯"), ran(1, "", "")].into_iter();
    let log = fake(move |line| {
        if line.starts_with("capture-pane") {
            screens.next().unwrap()
        } else {
            printed("")
        }
    });
    assert_eq!(
        send("%3", &["/a.png".into()], "x"),
        Err("The terminal has closed.".into())
    );
    assert_eq!(calls(&log).len(), 5);
}

#[test]
fn send_stops_at_the_first_paste_tmux_refuses() {
    let log = fake(|line| {
        if line.starts_with("set-buffer") {
            ran(1, "", "no space\nmore")
        } else {
            printed("")
        }
    });
    assert_eq!(send("%3", &[], "x"), Err("no space".into()));
    assert_eq!(calls(&log).len(), 1);
    let log = fake(|line| {
        if line.starts_with("set-buffer") {
            ran(1, "", "no space")
        } else {
            printed("❯")
        }
    });
    assert_eq!(send("%3", &["/a.png".into()], "x"), Err("no space".into()));
    assert_eq!(calls(&log).len(), 2);
}

#[test]
fn send_stops_when_the_space_after_an_image_is_refused() {
    let log = fake(|line| {
        if line.starts_with("send-keys") {
            ran(1, "", "pane gone")
        } else {
            printed("❯")
        }
    });
    assert_eq!(
        send("%3", &["/a.png".into(), "/b.png".into()], "x"),
        Err("pane gone".into())
    );
    assert_eq!(calls(&log).len(), 4);
}

#[test]
fn send_reports_a_refused_enter() {
    let log = fake(|line| {
        if line.starts_with("send-keys") {
            ran(1, "", "")
        } else {
            printed("")
        }
    });
    assert_eq!(send("%3", &[], ""), Err("tmux refused the command.".into()));
    assert_eq!(calls(&log).len(), 1);
}
