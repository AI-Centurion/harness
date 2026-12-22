use std::cell::RefCell;

use super::*;
use crate::check::turn::take;

#[test]
fn a_check_waits_while_another_holds_the_turn_and_gets_none_when_the_wait_runs_out() {
    let dir = temp_dir("turn");
    let lock = dir.join("lock");
    let said = RefCell::new(Vec::new());
    let say = |line: &str| said.borrow_mut().push(line.to_string());

    let first = take(&lock, Duration::ZERO, &say).expect("free");
    assert!(said.borrow().is_empty(), "a free turn says nothing");
    assert!(
        take(&lock, Duration::ZERO, &say).is_none(),
        "held, and no time to wait"
    );

    let release = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(200));
        drop(first);
    });
    assert!(
        take(&lock, Duration::from_secs(30), &say).is_some(),
        "let go while waiting"
    );
    release.join().unwrap();
    assert!(
        take(&dir.join("no-folder/lock"), Duration::ZERO, &say).is_some(),
        "no file to lock"
    );
    let said = said.take();
    assert!(
        said[0].starts_with("Waiting for another check") && said[1].starts_with("Waited"),
        "{said:?}"
    );
    assert!(
        said[2].starts_with("Could not wait for other checks"),
        "{said:?}"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}
