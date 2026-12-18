//! Looking for a newer release, and what Settings and the sidebar show.

use super::*;

pub(super) fn lock(app: &AppHandle) -> MutexGuard<'_, State> {
    app.state::<Updates>()
        .inner()
        .0
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

pub fn report(app: &AppHandle) -> Report {
    let status = lock(app);
    Report {
        version: app.package_info().version.to_string(),
        status: status.clone(),
    }
}

/// Every `RECHECK`, for as long as the app runs, looks for a newer version without showing the check itself.
pub fn start(app: AppHandle) {
    if cfg!(debug_assertions) {
        *lock(&app) = State::Dev;
        return;
    }
    std::thread::spawn(move || {
        std::thread::sleep(FIRST_CHECK);
        loop {
            if matches!(
                *lock(&app),
                State::Unchecked | State::UpToDate | State::Available { .. }
            ) {
                look(&app);
            }
            // Not after a failed install: `look` clears `failed` when a newer version appears, so each version is tried once.
            let ready = matches!(*lock(&app), State::Available { failed: None, .. });
            if ready
                && crate::with_db(&app.state::<crate::Db>(), |c| {
                    crate::db::get_setting(c, AUTO)
                })
                .ok()
                .flatten()
                .as_deref()
                    == Some("true")
            {
                let _ = install(&app);
            }
            std::thread::sleep(RECHECK);
        }
    });
}

/// Asks GitHub whether a newer version exists and shows the answer; when GitHub cannot be reached, the state stays as it is.
pub(super) fn look(app: &AppHandle) {
    let mut fetched = LOOKING.lock().unwrap_or_else(|e| e.into_inner());
    let found = latest(app);
    let shown = match &*lock(app) {
        State::Available { version, .. } => Some(version.clone()),
        _ => None,
    };
    // For a version not shown yet, or every NOTES_AGAIN, and before taking the lock: GitHub's API allows 60 requests an hour.
    let due = fetched.map_or(true, |at| at.elapsed() >= NOTES_AGAIN);
    let new_notes = match &found {
        Ok(Some(version)) if shown.as_ref() != Some(version) || due => {
            *fetched = Some(Instant::now());
            notes(app, version)
        }
        _ => Vec::new(),
    };
    let mut state = lock(app);
    *state = match (found, std::mem::take(&mut *state)) {
        // A click started an update while GitHub was asked.
        (_, s @ (State::Updating { .. } | State::Restarting { .. } | State::Dev)) => s,
        (
            Ok(Some(found)),
            State::Available {
                version,
                notes,
                failed,
                waiting,
            },
        ) if found == version => {
            // Empty when not fetched or GitHub failed: keep what is shown.
            let notes = if new_notes.is_empty() {
                notes
            } else {
                new_notes
            };
            State::Available {
                version,
                notes,
                failed,
                waiting,
            }
        }
        (Ok(Some(version)), _) => State::Available {
            version,
            notes: new_notes,
            failed: None,
            waiting: None,
        },
        (Ok(None), _) => State::UpToDate,
        (Err(_), s) => s,
    };
}

/// The latest release's version, when it is newer than the running one. The release web page, which redirects to it.
pub(super) fn latest(app: &AppHandle) -> Result<Option<String>, String> {
    let args = [
        "--no-location",
        "--max-time",
        "5",
        "--output",
        "/dev/null",
        "--write-out",
        "%{redirect_url}",
        LATEST_PAGE,
    ];
    let target = curl(&args)?;
    let tag = std::str::from_utf8(&target)
        .ok()
        .and_then(|t| t.strip_prefix(TAGS))
        .ok_or("GitHub's release page did not name the latest version.")?;
    let version = tag.strip_prefix('v').unwrap_or(tag);
    let latest = parse(version)
        .ok_or_else(|| format!("The latest release, \"{tag}\", is not named as a version."))?;
    Ok((latest > running(app)).then(|| version.to_string()))
}

pub(super) fn running(app: &AppHandle) -> [u64; 3] {
    let v = &app.package_info().version;
    [v.major, v.minor, v.patch]
}
