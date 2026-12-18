//! Keeps an installed Harness up to date: a few seconds after start and every 10 seconds, asks GitHub for this
//! repository's latest release and, when it is newer, says so. When the user clicks the upgrade button, or at once when
//! the "Restart automatically" setting (`AUTO`) is on, it downloads that release's .dmg, puts the app inside in place of
//! the installed one, and restarts into it.
//!
//! There is no signature of our own on a release: the download is trusted because GitHub serves it over HTTPS from
//! this repository's releases, and its checksum matches the one GitHub lists for it. Anyone who can publish a release
//! here can therefore put any app on every Mac that runs Harness. The checks below catch a corrupt or wrong download,
//! not a malicious release.
//!
//! Runs only `/usr/bin` tools, by absolute path and without a shell. Never in a development build.

use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use tauri::{AppHandle, Manager};

mod check;
mod download;
mod install;
mod notes;
mod steps;
mod swap;
mod system;
mod versions;
pub use check::*;
use download::*;
pub use install::*;
pub use notes::*;
use steps::*;
use swap::*;
use system::*;
pub use versions::*;

/// Followed by a version: that release, as GitHub's API describes it.
const RELEASE_TAGS: &str =
    "https://api.github.com/repos/codeallthethingz/harness-harness/releases/tags/v";
/// The web page, not the API: it redirects to the latest release's tag and has no 60-an-hour limit.
const LATEST_PAGE: &str = "https://github.com/codeallthethingz/harness-harness/releases/latest";
const TAGS: &str = "https://github.com/codeallthethingz/harness-harness/releases/tag/";
const RELEASES: &str =
    "https://api.github.com/repos/codeallthethingz/harness-harness/releases?per_page=30";
/// shortcut: GitHub's largest page, so the About dialog lists only the 100 newest releases; page through once there are more.
const ALL_RELEASES: &str =
    "https://api.github.com/repos/codeallthethingz/harness-harness/releases?per_page=100";
/// The heading release.yml writes above each release's list of merged pull requests.
const NOTES_HEADING: &str = "## What's new";
const MAX_ITEMS: usize = 50;
const MAX_ITEM_CHARS: usize = 200;
const DOWNLOADS: &str = "https://github.com/codeallthethingz/harness-harness/releases/download/";
const IDENTIFIER: &str = "dev.harness.desktop";
/// The setting key of Settings' "Restart automatically when a new version is available"; off when never saved.
pub const AUTO: &str = "auto_update";
/// Setting keys: the version that ran last, and the one that ran before it; the About dialog's "New since you last
/// looked" starts from the latter the first time it opens.
const LAST_RUN: &str = "last_run_version";
const PREVIOUS: &str = "previous_version";
/// The version running when the About dialog was last opened.
const ABOUT_SEEN: &str = "about_seen_version";
/// The names of the `harness` commands running agents have been told about (main.rs `HARNESS_COMMANDS`), one a line.
const ANNOUNCED: &str = "announced_commands";
const FIRST_CHECK: Duration = Duration::from_secs(5);
const RECHECK: Duration = Duration::from_secs(10);
/// Fetching the notes again for a version already shown picks up an older release published after it.
const NOTES_AGAIN: Duration = Duration::from_secs(300);
/// Bytes; the .dmg is about 5 MB.
const MAX_DMG: &str = "200000000";

#[derive(Clone, Default, serde::Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum State {
    #[default]
    Unchecked,
    UpToDate,
    /// Newer than the running version, not downloaded. `notes` lists what is new since the running version, newest
    /// first; `failed` is why the last click could not finish; `waiting` is why it could not start yet, which another
    /// click or the automatic update may get past.
    Available {
        version: String,
        notes: Vec<Notes>,
        failed: Option<String>,
        waiting: Option<String>,
    },
    /// Downloading and installing, after a click on the upgrade button. `downloaded` of `size` bytes; `size` is None
    /// when GitHub does not list it.
    Updating {
        version: String,
        downloaded: u64,
        size: Option<u64>,
    },
    /// Installed; quitting to open it.
    Restarting {
        version: String,
    },
    Dev,
}

/// One release's "What's new" items, as plain text.
#[derive(Clone, serde::Serialize)]
pub struct Notes {
    version: String,
    items: Vec<String>,
    /// When GitHub published it; only for the About dialog's list.
    #[serde(skip_serializing_if = "Option::is_none")]
    published: Option<String>,
}

#[derive(Default)]
pub struct Updates(Mutex<State>);

/// Held while the new version is copied and swapped in, and by the Exit hook from then on, so quitting never leaves half of it.
static SWAP: Mutex<()> = Mutex::new(());
/// One look at GitHub at a time, so the notes of a newly found version are fetched once; holds when they were last fetched.
static LOOKING: Mutex<Option<Instant>> = Mutex::new(None);

/// What Settings and the sidebar show.
#[derive(serde::Serialize)]
pub struct Report {
    /// The running version.
    version: String,
    status: State,
}

#[cfg(test)]
mod tests;
