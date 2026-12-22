//! Keeps the Mac from sleeping when idle while Harness runs, so the phone can reach it and workers carry on.
//! It runs `caffeinate -i -w <our pid>`, which ends by itself when Harness quits or crashes. Closing the lid still
//! sleeps the Mac.

use std::process::{Child, Command, Stdio};
use std::sync::Mutex;

use rusqlite::Connection;

use crate::db;

/// The setting key; on unless saved as "false".
pub const KEY: &str = "keep_awake";

static CAFFEINATE: Mutex<Option<Child>> = Mutex::new(None);

pub fn enabled(c: &Connection) -> Result<bool, String> {
    Ok(db::get_setting(c, KEY)?.as_deref() != Some("false"))
}

/// Starts `caffeinate` when `on` and it is not running, stops it when not `on`.
pub fn apply(on: bool) {
    let mut running = CAFFEINATE.lock().unwrap_or_else(|e| e.into_inner());
    switch(&mut running, on, || caffeinate(std::process::id()).spawn());
}

/// `caffeinate -i -w <pid>`: no idle sleep until the process `pid` ends.
fn caffeinate(pid: u32) -> Command {
    let mut command = Command::new("/usr/bin/caffeinate");
    command
        .args(["-i", "-w", &pid.to_string()])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    command
}

/// Puts a child made by `start` in `running` when `on` and none runs; stops the running one when not `on`.
fn switch(running: &mut Option<Child>, on: bool, start: impl FnOnce() -> std::io::Result<Child>) {
    // A child that ended (caffeinate killed by hand, say) counts as not running, so turning it on starts a new one.
    if running
        .as_mut()
        .is_some_and(|c| !matches!(c.try_wait(), Ok(None)))
    {
        *running = None;
    }
    match (on, running.take()) {
        (true, Some(child)) => *running = Some(child),
        (true, None) => match start() {
            Ok(child) => *running = Some(child),
            Err(e) => eprintln!("Could not start caffeinate to keep the Mac awake: {e}"),
        },
        (false, Some(mut child)) => {
            let _ = child.kill();
            let _ = child.wait();
        }
        (false, None) => {}
    }
}

#[cfg(test)]
mod tests;
