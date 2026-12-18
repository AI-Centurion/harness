use std::io;
use std::process::{Child, Command};

use super::*;

fn sleeper() -> io::Result<Child> {
    Command::new("/bin/sleep").arg("30").spawn()
}

/// A child that has already exited.
fn ended() -> Child {
    let mut child = Command::new("/usr/bin/true").spawn().unwrap();
    child.wait().unwrap();
    child
}

fn never() -> io::Result<Child> {
    panic!("started when it should not have")
}

fn alive(pid: u32) -> bool {
    Command::new("/bin/kill")
        .args(["-0", &pid.to_string()])
        .stderr(std::process::Stdio::null())
        .status()
        .unwrap()
        .success()
}

#[test]
fn on_unless_saved_as_false() {
    let c = db::open(":memory:").unwrap();
    assert_eq!(enabled(&c), Ok(true));
    db::set_setting(&c, KEY, "false").unwrap();
    assert_eq!(enabled(&c), Ok(false));
    db::set_setting(&c, KEY, "true").unwrap();
    assert_eq!(enabled(&c), Ok(true));
}

#[test]
fn enabled_passes_on_a_database_error() {
    // No migration, so there is no settings table.
    let c = Connection::open_in_memory().unwrap();
    assert!(enabled(&c).is_err());
}

#[test]
fn caffeinate_waits_on_the_given_process() {
    let command = caffeinate(42);
    assert_eq!(command.get_program(), "/usr/bin/caffeinate");
    assert_eq!(command.get_args().collect::<Vec<_>>(), ["-i", "-w", "42"]);
}

#[test]
fn turning_on_starts_one_and_turning_on_again_keeps_it() {
    let mut running = None;
    switch(&mut running, true, sleeper);
    let pid = running.as_ref().unwrap().id();
    switch(&mut running, true, never);
    assert_eq!(running.as_ref().map(Child::id), Some(pid));
    switch(&mut running, false, never);
}

#[test]
fn turning_on_after_it_ended_starts_a_new_one() {
    let mut running = Some(ended());
    switch(&mut running, true, sleeper);
    assert!(alive(running.as_ref().unwrap().id()));
    switch(&mut running, false, never);
}

#[test]
fn turning_off_an_ended_one_leaves_nothing_running() {
    let mut running = Some(ended());
    switch(&mut running, false, never);
    assert!(running.is_none());
}

#[test]
fn a_failed_start_leaves_nothing_running() {
    let mut running = None;
    switch(&mut running, true, || {
        Err(io::Error::other("no caffeinate"))
    });
    assert!(running.is_none());
}

#[test]
fn turning_off_stops_it() {
    let mut running = None;
    switch(&mut running, true, sleeper);
    let pid = running.as_ref().unwrap().id();
    switch(&mut running, false, never);
    assert!(running.is_none());
    assert!(!alive(pid));
}

#[test]
fn turning_off_when_none_runs_does_nothing() {
    let mut running = None;
    switch(&mut running, false, never);
    assert!(running.is_none());
}

#[test]
fn apply_off_with_none_running_starts_nothing() {
    // Only ever off in tests: on would start caffeinate and keep the Mac awake.
    apply(false);
    assert!(CAFFEINATE.lock().unwrap().is_none());
}
