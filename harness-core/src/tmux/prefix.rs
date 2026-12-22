//! The names of this build's tmux sessions.

/// The start of this build's tmux session names; a debug build's differs, so it never lists or takes the installed
/// app's sessions.
pub const PREFIX: &str = if cfg!(debug_assertions) {
    "harness-dev-"
} else {
    "harness-"
};
