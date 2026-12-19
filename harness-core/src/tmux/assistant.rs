//! The app's assistant session.

use super::*;

#[cfg(debug_assertions)]
macro_rules! prefix {
    () => {
        "harness-dev-"
    };
}
#[cfg(not(debug_assertions))]
macro_rules! prefix {
    () => {
        "harness-"
    };
}
/// The start of this build's tmux session names; a debug build's differs, so it never lists or takes the installed
/// app's sessions.
pub const PREFIX: &str = prefix!();
/// The assistant's tmux session (see `assistant`).
pub const ASSISTANT: &str = concat!(prefix!(), "assistant");
/// The session option holding the app start (`tools::Tools::start`) the assistant's Claude was started under.
pub(super) const ASSISTANT_START: &str = "@harness-assistant-start";

/// Starts the assistant's tmux session in `folder`, on the main login, running `command` in it, or finds it running.
/// One left from an earlier app start holds an old port and token for the tool server, so Claude is started again in
/// its pane with `--continue`.
pub fn assistant(folder: &str, start: &str, command: &str) -> Result<(), String> {
    if sessions().iter().any(|s| s == ASSISTANT) {
        if assistant_started_under(start)? {
            return Ok(());
        }
        set_account(ASSISTANT, &Login::main())?;
        // -k ends the old Claude; the new shell gets the session's environment as just set.
        respawn_assistant(&format!("{command} --continue"))?;
    } else {
        tmux_ok(&["new-session", "-d", "-s", ASSISTANT, "-c", folder])?;
        // The pane's shell started before the environment was set, so it is started again, running the command.
        set_account(ASSISTANT, &Login::main())
            .and_then(|_| respawn_assistant(command))
            .inspect_err(|_| kill(ASSISTANT))?;
    }
    tmux_ok(&[
        "set-option",
        "-t",
        &format!("={ASSISTANT}:"),
        ASSISTANT_START,
        start,
    ])
}

/// Whether the running assistant's Claude was started under the app start `start`; an error for a session of its
/// name that Harness did not start.
pub(super) fn assistant_started_under(start: &str) -> Result<bool, String> {
    let out = tmux(&[
        "show-options",
        "-qv",
        "-t",
        &format!("={ASSISTANT}:"),
        ASSISTANT_START,
    ])?;
    match String::from_utf8_lossy(&out.stdout).trim() {
        s if s == start => Ok(true),
        "" => Err(format!("A tmux session named {ASSISTANT}, not started by Harness, is in the way. End it, then try again.")),
        _ => Ok(false),
    }
}

/// Runs `command` afresh in the assistant's first pane, leaving a shell after it; -k ends what ran there.
pub(super) fn respawn_assistant(command: &str) -> Result<(), String> {
    let args = [
        vec![
            "respawn-pane".into(),
            "-k".into(),
            "-t".into(),
            lowest_pane(ASSISTANT)?,
        ],
        pane_command(&default_shell(), command),
    ]
    .concat();
    tmux_ok(&args.iter().map(String::as_str).collect::<Vec<_>>())
}
