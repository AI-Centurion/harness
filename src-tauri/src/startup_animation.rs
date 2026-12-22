//! Whether the page plays the start-up animation (src/startup/): each time the user starts Harness, but not when an
//! update restarts it. That restart is a new process, so the one that ends leaves it a file (`MARKER`).

use std::path::{Path, PathBuf};

use tauri::plugin::{Builder, TauriPlugin};
use tauri::Wry;

/// Set in the page when the user started the app. The page's name for it: src/startup/startedByUser.ts.
const PAGE_FLAG: &str = "__HARNESS_STARTED_BY_USER__";

/// In the app's data folder from just before an update restarts Harness until it has started again.
const MARKER: &str = "restarting-after-update";

/// Sets `PAGE_FLAG` in the page before its scripts run, unless an update restarted Harness.
pub(crate) fn page_flag() -> TauriPlugin<Wry> {
    let builder = Builder::new("startup-animation");
    let after_update = data_folder().is_some_and(|d| take_marker(&d));
    if after_update {
        builder
    } else {
        builder.js_init_script(format!("window.{PAGE_FLAG} = true;"))
    }
    .build()
}

/// Call just before an update restarts Harness. Best effort: without the file the animation plays.
pub(crate) fn skip_after_update() {
    if let Some(Err(e)) = data_folder().map(|d| leave_marker(&d)) {
        eprintln!("Could not note that an update restarts Harness: {e}");
    }
}

/// The app's data folder, known before Tauri has made the app.
fn data_folder() -> Option<PathBuf> {
    std::env::var("HOME")
        .ok()
        .map(|home| harness_core::cli::app_data(&home))
}

fn leave_marker(folder: &Path) -> std::io::Result<()> {
    std::fs::write(folder.join(MARKER), "")
}

/// Whether the marker was there; it is gone afterwards, so it counts for one start.
fn take_marker(folder: &Path) -> bool {
    std::fs::remove_file(folder.join(MARKER)).is_ok()
}

#[cfg(test)]
mod tests;
