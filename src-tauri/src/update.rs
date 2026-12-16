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

/// Followed by a version: that release, as GitHub's API describes it.
const RELEASE_TAGS: &str = "https://api.github.com/repos/codeallthethingz/harness-harness/releases/tags/v";
/// The web page, not the API: it redirects to the latest release's tag and has no 60-an-hour limit.
const LATEST_PAGE: &str = "https://github.com/codeallthethingz/harness-harness/releases/latest";
const TAGS: &str = "https://github.com/codeallthethingz/harness-harness/releases/tag/";
const RELEASES: &str = "https://api.github.com/repos/codeallthethingz/harness-harness/releases?per_page=30";
/// shortcut: GitHub's largest page, so the About dialog lists only the 100 newest releases; page through once there are more.
const ALL_RELEASES: &str = "https://api.github.com/repos/codeallthethingz/harness-harness/releases?per_page=100";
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
    Available { version: String, notes: Vec<Notes>, failed: Option<String>, waiting: Option<String> },
    /// Downloading and installing, after a click on the upgrade button. `downloaded` of `size` bytes; `size` is None
    /// when GitHub does not list it.
    Updating { version: String, downloaded: u64, size: Option<u64> },
    /// Installed; quitting to open it.
    Restarting { version: String },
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

fn lock(app: &AppHandle) -> MutexGuard<'_, State> {
    app.state::<Updates>().inner().0.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn report(app: &AppHandle) -> Report {
    let status = lock(app);
    Report { version: app.package_info().version.to_string(), status: status.clone() }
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
            if matches!(*lock(&app), State::Unchecked | State::UpToDate | State::Available { .. }) {
                look(&app);
            }
            // Not after a failed install: `look` clears `failed` when a newer version appears, so each version is tried once.
            let ready = matches!(*lock(&app), State::Available { failed: None, .. });
            if ready && crate::with_db(&app.state::<crate::Db>(), |c| crate::db::get_setting(c, AUTO)).ok().flatten().as_deref() == Some("true") {
                let _ = install(&app);
            }
            std::thread::sleep(RECHECK);
        }
    });
}

/// Asks GitHub whether a newer version exists and shows the answer; when GitHub cannot be reached, the state stays as it is.
fn look(app: &AppHandle) {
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
        (Ok(Some(found)), State::Available { version, notes, failed, waiting }) if found == version => {
            // Empty when not fetched or GitHub failed: keep what is shown.
            let notes = if new_notes.is_empty() { notes } else { new_notes };
            State::Available { version, notes, failed, waiting }
        }
        (Ok(Some(version)), _) => State::Available { version, notes: new_notes, failed: None, waiting: None },
        (Ok(None), _) => State::UpToDate,
        (Err(_), s) => s,
    };
}

/// Downloads and installs the version the upgrade button shows, then quits and opens it. Through the normal exit, so
/// the Exit hook in main.rs runs first; Tauri then relaunches the bundle at the path this process started from with
/// `open -n`.
/// A click while an update is under way, from the Mac or the phone, leaves that one to finish.
pub fn install(app: &AppHandle) -> Result<(), String> {
    let (version, notes) = {
        let mut state = lock(app);
        let State::Available { version, notes, .. } = &*state else {
            return match *state {
                State::Updating { .. } | State::Restarting { .. } => Ok(()),
                _ => Err("No newer version was found.".into()),
            };
        };
        let shown = (version.clone(), notes.clone());
        *state = State::Updating { version: version.clone(), downloaded: 0, size: None };
        shown
    };
    match update(app, &version) {
        Ok(()) => {
            *lock(app) = State::Restarting { version };
            app.request_restart();
            Ok(())
        }
        Err(stop) => {
            let reason = stop.reason().to_string();
            eprintln!("Harness could not update itself: {reason}");
            *lock(app) = stopped(version, notes, stop);
            Err(reason)
        }
    }
}

/// Why an update stopped before it was installed.
#[derive(Clone, Debug, PartialEq)]
enum Stop {
    /// The release is published but its download is not uploaded yet: trying again later may work.
    Later(String),
    Failed(String),
}

impl Stop {
    fn reason(&self) -> &str {
        match self {
            Stop::Later(reason) | Stop::Failed(reason) => reason,
        }
    }
}

impl From<String> for Stop {
    fn from(reason: String) -> Self {
        Stop::Failed(reason)
    }
}

/// The upgrade button's state after an update of `version` stopped: a failure is kept, so the automatic update does
/// not try that version again; a download not uploaded yet is shown as waiting, and tried again.
fn stopped(version: String, notes: Vec<Notes>, stop: Stop) -> State {
    match stop {
        Stop::Later(reason) => State::Available { version, notes, failed: None, waiting: Some(reason) },
        Stop::Failed(reason) => State::Available { version, notes, failed: Some(reason), waiting: None },
    }
}

/// Quits and opens Harness again, through the same exit as an update, so the tmux sessions keep running. Not while an
/// update is under way: that one restarts by itself.
pub fn restart(app: &AppHandle) -> Result<(), String> {
    if matches!(*lock(app), State::Updating { .. } | State::Restarting { .. }) {
        return Err("Harness is updating and restarts by itself when it is done.".into());
    }
    app.request_restart();
    Ok(())
}

/// Called by the Exit hook: waits for a swap under way and keeps any other from starting.
pub fn hold() {
    std::mem::forget(SWAP.lock().unwrap_or_else(|e| e.into_inner()));
}

/// The latest release's version, when it is newer than the running one. The release web page, which redirects to it.
fn latest(app: &AppHandle) -> Result<Option<String>, String> {
    let args = ["--no-location", "--max-time", "5", "--output", "/dev/null", "--write-out", "%{redirect_url}", LATEST_PAGE];
    let target = curl(&args)?;
    let tag = std::str::from_utf8(&target)
        .ok()
        .and_then(|t| t.strip_prefix(TAGS))
        .ok_or("GitHub's release page did not name the latest version.")?;
    let version = tag.strip_prefix('v').unwrap_or(tag);
    let latest = parse(version).ok_or_else(|| format!("The latest release, \"{tag}\", is not named as a version."))?;
    Ok((latest > running(app)).then(|| version.to_string()))
}

fn running(app: &AppHandle) -> [u64; 3] {
    let v = &app.package_info().version;
    [v.major, v.minor, v.patch]
}

/// Installs release `shown` in place of the running app, whose files stay open until it quits. By its tag, not
/// /releases/latest: GitHub caches that for a minute, so right after a release it can still name the running version.
fn update(app: &AppHandle, shown: &str) -> Result<(), Stop> {
    let installed = bundle()?;
    let release = fetch_release(shown)?;
    let version = shown_version(&release, shown, running(app))?;
    let parent = writable_parent(&installed)?;
    let (url, size, digest) = dmg_asset(&release, version)?;
    let mut scratch = Scratch::new()?;
    let dmg = scratch.dir.join("Harness.dmg");
    download_dmg(app, url, size, &dmg)?;
    // shortcut: a release without a listed checksum is installed unchecked; GitHub lists one for every asset uploaded
    // since mid-2025, so make it required if that ever changes.
    if let Some(digest) = digest {
        verify_checksum(&dmg, digest, version)?;
    }
    let new = mount_dmg(&mut scratch, &dmg, version)?;
    verify_app(&new, version)?;
    swap_in(&new, &installed, parent, version, &mut scratch)?;
    Ok(())
}

/// Release `version`, as GitHub's API describes it.
fn fetch_release(version: &str) -> Result<serde_json::Value, String> {
    let answer = curl(&["--max-time", "30", "--header", "Accept: application/vnd.github+json", &release_url(version)])?;
    serde_json::from_slice(&answer).map_err(|e| format!("GitHub's answer about version {version} could not be read: {e}"))
}

fn release_url(version: &str) -> String {
    format!("{RELEASE_TAGS}{version}")
}

/// The release's version, without its "v", when it is `shown` and newer than `running`.
fn shown_version<'a>(release: &'a serde_json::Value, shown: &str, running: [u64; 3]) -> Result<&'a str, String> {
    let tag = release["tag_name"].as_str().unwrap_or_default();
    let version = tag.strip_prefix('v').unwrap_or(tag);
    if version != shown {
        return Err(format!("GitHub answered with release \"{tag}\" when asked for version {shown}."));
    }
    let parsed = parse(version).ok_or_else(|| format!("The release \"{tag}\" is not named as a version."))?;
    if parsed <= running {
        return Err(format!("Version {version} is not newer than the running one."));
    }
    Ok(version)
}

/// The folder holding the installed app, when both it and the app can be changed.
fn writable_parent(installed: &Path) -> Result<&Path, String> {
    let parent = installed.parent().ok_or("Harness is not in a folder.")?;
    if !writable(parent) || !writable(installed) {
        return Err(format!(
            "Harness cannot update itself because it is not in a folder you can change ({}). Move it to Applications.",
            parent.display()
        ));
    }
    Ok(parent)
}

/// The URL, size and checksum of the release's Apple silicon .dmg, which must be on this project's release page. A
/// release without one is waited for, as its .dmg may still be uploading.
fn dmg_asset<'a>(release: &'a serde_json::Value, version: &str) -> Result<(&'a str, Option<u64>, Option<&'a str>), Stop> {
    let asset = release["assets"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|a| a["name"].as_str().is_some_and(|n| n.ends_with("_aarch64.dmg")))
        .ok_or_else(|| Stop::Later(format!("The download of version {version} for this Mac is not ready yet. Try again in a minute.")))?;
    let url = asset["browser_download_url"]
        .as_str()
        .filter(|u| u.starts_with(DOWNLOADS))
        .ok_or_else(|| Stop::Failed(format!("Version {version}'s download is not on this project's release page.")))?;
    Ok((url, asset["size"].as_u64(), asset["digest"].as_str()))
}

/// Downloads `url` to `dmg`, showing its size on disk in the upgrade button's fill as it grows.
fn download_dmg(app: &AppHandle, url: &str, size: Option<u64>, dmg: &Path) -> Result<(), String> {
    let dmg_arg = dmg.to_str().ok_or("The temporary folder's name is not text.")?;
    let status = &app.state::<Updates>().inner().0;
    track_download(status, size, dmg, || curl(&["--max-time", "600", "--max-filesize", MAX_DMG, "--output", dmg_arg, url]))
}

/// Runs `fetch`, which writes `dmg`, and records `dmg`'s size on disk in `status` every 250 ms while it runs, and once
/// more when it ends: a download quicker than a sample would otherwise leave the fill part way while it is installed.
fn track_download(status: &Mutex<State>, size: Option<u64>, dmg: &Path, fetch: impl FnOnce() -> Result<Vec<u8>, String>) -> Result<(), String> {
    let record = || {
        let got = std::fs::metadata(dmg).map_or(0, |m| m.len());
        if let State::Updating { downloaded, size: total, .. } = &mut *status.lock().unwrap_or_else(|e| e.into_inner()) {
            (*downloaded, *total) = (got, size);
        }
    };
    let done = std::sync::atomic::AtomicBool::new(false);
    let fetched = std::thread::scope(|s| {
        s.spawn(|| {
            while !done.load(std::sync::atomic::Ordering::Relaxed) {
                record();
                std::thread::sleep(Duration::from_millis(250));
            }
        });
        let result = fetch();
        done.store(true, std::sync::atomic::Ordering::Relaxed);
        result
    });
    record();
    fetched.map(|_| ())
}

/// Fails unless `dmg`'s SHA-256 is the one in `digest`, GitHub's "sha256:<hex>".
fn verify_checksum(dmg: &Path, digest: &str, version: &str) -> Result<(), String> {
    let expected = expected_sha256(digest)?;
    let shasum_output = run(Command::new("/usr/bin/shasum").args(["-a", "256"]).arg(dmg))?;
    if !sha256_matches(&shasum_output, expected) {
        return Err(format!("The download of version {version} was damaged: its checksum does not match."));
    }
    Ok(())
}

/// The hex digest in GitHub's "sha256:<hex>".
fn expected_sha256(digest: &str) -> Result<&str, String> {
    digest.strip_prefix("sha256:").ok_or_else(|| format!("Unknown kind of checksum: {digest}"))
}

/// Whether `shasum`'s output, "<hex>  <path>", starts with `expected`, in either case.
fn sha256_matches(shasum_output: &str, expected: &str) -> bool {
    shasum_output.split_whitespace().next().is_some_and(|s| s.eq_ignore_ascii_case(expected))
}

/// Attaches `dmg`, read-only, inside the scratch folder; returns the Harness.app path inside it.
fn mount_dmg(scratch: &mut Scratch, dmg: &Path, version: &str) -> Result<PathBuf, String> {
    let mount = scratch.dir.join("mount");
    std::fs::create_dir(&mount).map_err(|e| e.to_string())?;
    run(Command::new("/usr/bin/hdiutil")
        .args(["attach", "-nobrowse", "-readonly", "-noautoopen", "-mountpoint"])
        .arg(&mount)
        .arg(dmg))
    .map_err(|e| format!("The download of version {version} could not be opened: {e}"))?;
    scratch.mounted = true;
    Ok(mount.join("Harness.app"))
}

/// Fails unless `new` is a Harness.app folder of `version`, with a valid code signature.
fn verify_app(new: &Path, version: &str) -> Result<(), String> {
    if !std::fs::symlink_metadata(new).is_ok_and(|m| m.is_dir()) {
        return Err(format!("The download of version {version} does not contain Harness."));
    }
    let plist = new.join("Contents/Info.plist");
    let key = |key: &str| run(Command::new("/usr/bin/plutil").args(["-extract", key, "raw", "-o", "-"]).arg(&plist));
    if key("CFBundleIdentifier")?.trim() != IDENTIFIER || key("CFBundleShortVersionString")?.trim() != version {
        return Err(format!("The download of version {version} contains a different app or version."));
    }
    run(Command::new("/usr/bin/codesign").args(["--verify", "--deep", "--strict"]).arg(new))
        .map_err(|e| format!("The app in the download of version {version} is damaged: {e}"))?;
    Ok(())
}

/// Puts a copy of `new` at `installed` and removes the app that was there. If the copy cannot be put in place, the old
/// app goes back; `scratch` removes a half-made copy.
fn swap_in(new: &Path, installed: &Path, parent: &Path, version: &str, scratch: &mut Scratch) -> Result<(), String> {
    // Copied next to the installed app first, so the swap below is two renames within one folder.
    let name = installed.file_name().ok_or("Harness is not in a folder.")?.to_string_lossy().into_owned();
    let pid = std::process::id();
    let staged = parent.join(format!("{name}.new-{pid}"));
    let old = parent.join(format!("{name}.old-{pid}"));
    let _swap = SWAP.lock().unwrap_or_else(|e| e.into_inner());
    let _ = std::fs::remove_dir_all(&staged);
    scratch.staged = Some(staged.clone());
    run(Command::new("/usr/bin/ditto").arg(new).arg(&staged)).map_err(|e| format!("Could not copy version {version}: {e}"))?;
    std::fs::rename(installed, &old).map_err(|e| format!("Could not move the installed Harness aside: {e}"))?;
    if let Err(e) = std::fs::rename(&staged, installed) {
        let _ = std::fs::rename(&old, installed);
        return Err(format!("Could not put version {version} in place: {e}"));
    }
    scratch.staged = None;
    // Removed now: this process keeps running from its open files, and anything it loads later from its bundle it
    // looks up by the installed path, which is the new version's from here on, not this folder.
    if let Err(e) = std::fs::remove_dir_all(&old) {
        eprintln!("Harness could not remove the previous version at {}: {e}", old.display());
    }
    Ok(())
}

/// The "What's new" items of each release after the running version up to `new`, newest first. Empty when GitHub
/// cannot be reached or no release has the section: the notes are never a reason for an update to fail.
fn notes(app: &AppHandle, new: &str) -> Vec<Notes> {
    let (running, Some(new)) = (running(app), parse(new)) else { return Vec::new() };
    let Ok(answer) = curl(&["--max-time", "30", "--header", "Accept: application/vnd.github+json", RELEASES]) else {
        return Vec::new();
    };
    let releases: Vec<serde_json::Value> = serde_json::from_slice(&answer).unwrap_or_default();
    let mut found: Vec<([u64; 3], Notes)> = releases
        .iter()
        .filter(|r| r["draft"] != true && r["prerelease"] != true)
        .filter_map(|r| {
            let tag = r["tag_name"].as_str()?;
            let version = tag.strip_prefix('v').unwrap_or(tag);
            let v = parse(version).filter(|v| *v > running && *v <= new)?;
            let items = whats_new(r["body"].as_str()?);
            (!items.is_empty()).then(|| (v, Notes { version: version.into(), items, published: None }))
        })
        .collect();
    found.sort_by(|a, b| b.0.cmp(&a.0));
    let mut left = MAX_ITEMS;
    found
        .into_iter()
        .filter_map(|(_, mut n)| {
            n.items.truncate(left);
            left -= n.items.len();
            (!n.items.is_empty()).then_some(n)
        })
        .collect()
}

/// At start-up: when the version has changed since the last run, the one that ran then becomes the previous version.
/// On a first run there is none.
pub fn record_version(conn: &rusqlite::Connection, current: &str) -> Result<(), String> {
    let last = crate::db::get_setting(conn, LAST_RUN)?;
    if last.as_deref() == Some(current) {
        return Ok(());
    }
    if let Some(last) = last {
        crate::db::set_setting(conn, PREVIOUS, &last)?;
    }
    crate::db::set_setting(conn, LAST_RUN, current)
}

/// The names of the `harness` commands agents have been told about; None before the first run that recorded them.
pub fn announced_commands(conn: &rusqlite::Connection) -> Result<Option<Vec<String>>, String> {
    Ok(crate::db::get_setting(conn, ANNOUNCED)?.map(|s| s.lines().map(String::from).collect()))
}

/// Saves `names` as the `harness` commands agents have been told about.
pub fn set_announced_commands(conn: &rusqlite::Connection, names: &[&str]) -> Result<(), String> {
    crate::db::set_setting(conn, ANNOUNCED, &names.join("\n"))
}

/// The version that ran before this one, if any.
pub fn previous_version(conn: &rusqlite::Connection) -> Result<Option<String>, String> {
    crate::db::get_setting(conn, PREVIOUS)
}

/// The version that was running when the About dialog was last opened, if it ever was.
pub fn seen_version(conn: &rusqlite::Connection) -> Result<Option<String>, String> {
    crate::db::get_setting(conn, ABOUT_SEEN)
}

/// Saves that the About dialog was opened while `version` ran.
pub fn mark_seen(conn: &rusqlite::Connection, version: &str) -> Result<(), String> {
    crate::db::set_setting(conn, ABOUT_SEEN, version)
}

/// Every release, newest first, with its date and "What's new" items, for the About dialog. Releases before v0.4.0
/// have no such section, so their list is empty.
pub fn history() -> Result<Vec<Notes>, String> {
    let answer = curl(&["--max-time", "30", "--header", "Accept: application/vnd.github+json", ALL_RELEASES])?;
    let releases: Vec<serde_json::Value> = serde_json::from_slice(&answer).map_err(|e| format!("Could not read GitHub's answer: {e}"))?;
    let mut found: Vec<([u64; 3], Notes)> = releases
        .iter()
        .filter(|r| r["draft"] != true && r["prerelease"] != true)
        .filter_map(|r| {
            let tag = r["tag_name"].as_str()?;
            let version = tag.strip_prefix('v').unwrap_or(tag);
            let items = r["body"].as_str().map(whats_new).unwrap_or_default();
            let published = r["published_at"].as_str().map(String::from);
            Some((parse(version)?, Notes { version: version.into(), items, published }))
        })
        .collect();
    found.sort_by(|a, b| b.0.cmp(&a.0));
    Ok(found.into_iter().map(|(_, n)| n).collect())
}

/// The "- " items under `NOTES_HEADING` in a release's text, as plain text: a Markdown link keeps only its text and
/// release.yml's trailing " (#123)" goes. The text is anyone's who can publish a release, so it is capped and the app
/// shows it only as text.
fn whats_new(body: &str) -> Vec<String> {
    body.lines()
        .map(str::trim_end)
        .skip_while(|l| *l != NOTES_HEADING)
        .skip(1)
        .take_while(|l| !l.starts_with('#'))
        .filter_map(|l| l.strip_prefix("- "))
        .map(|l| {
            let text = unlink(l);
            let number = |n: &str| n.strip_suffix(')').is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
            let text = match text.rsplit_once(" (#") {
                Some((title, n)) if number(n) => title,
                _ => text.as_str(),
            };
            let text: String = text.chars().filter(|c| !c.is_control()).collect();
            let text = text.trim();
            match text.char_indices().nth(MAX_ITEM_CHARS) {
                Some((i, _)) => format!("{}…", &text[..i]),
                None => text.to_string(),
            }
        })
        .filter(|t| !t.is_empty())
        .take(MAX_ITEMS)
        .collect()
}

/// `[text](url)` becomes `text`; anything else is left as it is.
fn unlink(line: &str) -> String {
    let mut out = String::new();
    let mut rest = line;
    while let Some(open) = rest.find('[') {
        let after = &rest[open + 1..];
        let Some((text, tail)) = after.split_once("](") else { break };
        let Some(close) = tail.find(')') else { break };
        if text.contains('[') {
            out.push_str(&rest[..=open]);
            rest = after;
            continue;
        }
        out.push_str(&rest[..open]);
        out.push_str(text);
        rest = &tail[close + 1..];
    }
    out.push_str(rest);
    out
}

/// The .app folder this process runs from.
fn bundle() -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    exe.ancestors()
        .nth(3)
        .filter(|p| p.extension().is_some_and(|e| e == "app"))
        .map(Path::to_path_buf)
        .ok_or_else(|| "Harness is not running from an app, so it does not update itself.".into())
}

fn writable(path: &Path) -> bool {
    std::ffi::CString::new(path.as_os_str().as_bytes()).is_ok_and(|p| unsafe { libc::access(p.as_ptr(), libc::W_OK) } == 0)
}

/// `[major, minor, patch]` of "1.2.3".
fn parse(version: &str) -> Option<[u64; 3]> {
    let mut parts = version.split('.').map(|p| p.parse::<u64>().ok());
    let v = [parts.next()??, parts.next()??, parts.next()??];
    parts.next().is_none().then_some(v)
}

/// HTTPS only, redirects included unless `--no-location` follows; `--disable` (first) skips the user's ~/.curlrc. The User-Agent names only the app.
fn curl(args: &[&str]) -> Result<Vec<u8>, String> {
    let out = Command::new("/usr/bin/curl")
        .args(["--disable", "--fail", "--silent", "--show-error", "--location", "--proto", "=https", "--proto-redir", "=https"])
        .args(["--connect-timeout", "15", "--user-agent", "Harness"])
        .args(args)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("Could not run curl: {e}"))?;
    if !out.status.success() {
        return Err(format!("Could not reach GitHub: {}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok(out.stdout)
}

/// Its output, or its error output when it fails.
fn run(cmd: &mut Command) -> Result<String, String> {
    let out = cmd.stdin(Stdio::null()).output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// A private temporary folder for one update; on drop, on success and on every failure, detaches the disk image and
/// removes the folder and any half-installed copy.
struct Scratch {
    dir: PathBuf,
    mounted: bool,
    staged: Option<PathBuf>,
}

impl Scratch {
    fn new() -> Result<Self, String> {
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("harness-update-{}-{nanos}", std::process::id()));
        std::fs::DirBuilder::new().mode(0o700).create(&dir).map_err(|e| format!("Could not make a temporary folder: {e}"))?;
        Ok(Scratch { dir, mounted: false, staged: None })
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        if let Some(staged) = &self.staged {
            let _ = std::fs::remove_dir_all(staged);
        }
        let mount = self.dir.join("mount");
        let detach = |force: bool| {
            run(Command::new("/usr/bin/hdiutil").arg("detach").args(force.then_some("-force")).arg(&mount)).is_ok()
        };
        if self.mounted && !detach(false) && !detach(true) {
            // Left in place rather than deleting through a disk image that is still attached.
            eprintln!("Harness could not detach {}", mount.display());
            return;
        }
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn release(tag: &str, assets: serde_json::Value) -> serde_json::Value {
        json!({ "tag_name": tag, "assets": assets })
    }

    fn dmg(url: &str) -> serde_json::Value {
        json!([
            { "name": "Harness_1.3.0_x64.dmg", "browser_download_url": format!("{DOWNLOADS}v1.3.0/Harness_1.3.0_x64.dmg") },
            { "name": "Harness_1.3.0_aarch64.dmg", "browser_download_url": url, "size": 5000, "digest": "sha256:ab12" },
        ])
    }

    #[test]
    fn the_release_is_fetched_by_the_version_the_button_shows() {
        // GitHub's /releases/latest can still name 0.262.0 for a minute after 0.263.0 is published; the tag's own
        // address names the release the button shows.
        assert_eq!(release_url("0.263.0"), "https://api.github.com/repos/codeallthethingz/harness-harness/releases/tags/v0.263.0");
        assert_eq!(shown_version(&release("v0.263.0", json!([])), "0.263.0", [0, 262, 0]), Ok("0.263.0"));
    }

    #[test]
    fn a_release_tagged_without_the_v_is_the_same_version() {
        assert_eq!(shown_version(&release("2.0.0", json!([])), "2.0.0", [1, 9, 9]), Ok("2.0.0"));
    }

    #[test]
    fn a_release_of_another_version_is_refused() {
        assert_eq!(
            shown_version(&release("v0.262.0", json!([])), "0.263.0", [0, 261, 0]),
            Err("GitHub answered with release \"v0.262.0\" when asked for version 0.263.0.".into())
        );
        assert_eq!(
            shown_version(&json!({}), "0.263.0", [0, 261, 0]),
            Err("GitHub answered with release \"\" when asked for version 0.263.0.".into())
        );
    }

    #[test]
    fn the_same_or_an_older_release_is_not_newer() {
        for running in [[1, 3, 0], [1, 3, 1], [2, 0, 0]] {
            assert_eq!(
                shown_version(&release("v1.3.0", json!([])), "1.3.0", running),
                Err("Version 1.3.0 is not newer than the running one.".into())
            );
        }
    }

    #[test]
    fn a_tag_that_is_not_a_version_is_refused() {
        assert_eq!(
            shown_version(&release("v1.3", json!([])), "1.3", [0, 0, 1]),
            Err("The release \"v1.3\" is not named as a version.".into())
        );
    }

    #[test]
    fn a_missing_download_waits_and_a_failure_is_kept() {
        let notes = vec![Notes { version: "1.3.0".into(), items: vec!["fix: it".into()], published: None }];
        let waiting = stopped("1.3.0".into(), notes.clone(), Stop::Later("not yet".into()));
        let State::Available { version, notes: kept, failed, waiting } = waiting else { panic!("not available") };
        assert_eq!((version.as_str(), kept.len(), failed, waiting.as_deref()), ("1.3.0", 1, None, Some("not yet")));

        let failure = stopped("1.3.0".into(), notes, Stop::Failed("disk full".into()));
        let State::Available { failed, waiting, .. } = failure else { panic!("not available") };
        assert_eq!((failed.as_deref(), waiting), (Some("disk full"), None));
    }

    #[test]
    fn a_stop_gives_its_reason() {
        assert_eq!(Stop::Later("not yet".into()).reason(), "not yet");
        assert_eq!(Stop::Failed("disk full".into()).reason(), "disk full");
        assert_eq!(Stop::from("x".to_string()), Stop::Failed("x".into()));
    }

    #[test]
    fn the_apple_silicon_dmg_gives_its_url_size_and_checksum() {
        let url = format!("{DOWNLOADS}v1.3.0/Harness_1.3.0_aarch64.dmg");
        let release = release("v1.3.0", dmg(&url));
        assert_eq!(dmg_asset(&release, "1.3.0"), Ok((url.as_str(), Some(5000), Some("sha256:ab12"))));
    }

    #[test]
    fn a_dmg_without_size_or_checksum_gives_none_for_them() {
        let url = format!("{DOWNLOADS}v1.3.0/Harness_1.3.0_aarch64.dmg");
        let release = release("v1.3.0", json!([{ "name": "Harness_1.3.0_aarch64.dmg", "browser_download_url": url }]));
        assert_eq!(dmg_asset(&release, "1.3.0"), Ok((url.as_str(), None, None)));
    }

    #[test]
    fn a_release_without_an_apple_silicon_dmg_is_refused() {
        let no_dmg = Stop::Later("The download of version 1.3.0 for this Mac is not ready yet. Try again in a minute.".into());
        let x64_only = json!([{ "name": "Harness_1.3.0_x64.dmg", "browser_download_url": format!("{DOWNLOADS}x") }]);
        assert_eq!(dmg_asset(&release("v1.3.0", x64_only), "1.3.0"), Err(no_dmg.clone()));
        assert_eq!(dmg_asset(&release("v1.3.0", json!([])), "1.3.0"), Err(no_dmg.clone()));
        assert_eq!(dmg_asset(&json!({ "tag_name": "v1.3.0" }), "1.3.0"), Err(no_dmg));
    }

    #[test]
    fn a_download_from_another_host_is_refused() {
        let elsewhere = Stop::Failed("Version 1.3.0's download is not on this project's release page.".into());
        let release_elsewhere = release("v1.3.0", dmg("https://example.com/Harness_1.3.0_aarch64.dmg"));
        assert_eq!(dmg_asset(&release_elsewhere, "1.3.0"), Err(elsewhere.clone()));
        let no_url = release("v1.3.0", json!([{ "name": "Harness_1.3.0_aarch64.dmg" }]));
        assert_eq!(dmg_asset(&no_url, "1.3.0"), Err(elsewhere));
    }

    fn downloading() -> Mutex<State> {
        Mutex::new(State::Updating { version: "1.3.0".into(), downloaded: 0, size: None })
    }

    fn progress(status: &Mutex<State>) -> (u64, Option<u64>) {
        match &*status.lock().unwrap() {
            State::Updating { downloaded, size, .. } => (*downloaded, *size),
            _ => panic!("not updating"),
        }
    }

    fn write_dmg(dmg: &Path, bytes: usize) -> Result<Vec<u8>, String> {
        std::fs::write(dmg, vec![0; bytes]).map(|_| Vec::new()).map_err(|e| e.to_string())
    }

    #[test]
    fn a_finished_download_shows_all_its_bytes_even_when_quicker_than_a_sample() {
        let dir = TempFolder::new("download-done");
        let dmg = dir.0.join("Harness.dmg");
        let status = downloading();
        let fetch = || {
            std::thread::sleep(Duration::from_millis(50));
            write_dmg(&dmg, 5000)
        };
        assert_eq!(track_download(&status, Some(5000), &dmg, fetch), Ok(()));
        assert_eq!(progress(&status), (5000, Some(5000)));
    }

    #[test]
    fn a_download_under_way_shows_the_bytes_so_far() {
        let dir = TempFolder::new("download-under-way");
        let dmg = dir.0.join("Harness.dmg");
        let status = downloading();
        let mut seen = (0, None);
        let fetch = || {
            write_dmg(&dmg, 1000)?;
            let deadline = Instant::now() + Duration::from_secs(2);
            while progress(&status).0 != 1000 && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(10));
            }
            seen = progress(&status);
            write_dmg(&dmg, 5000)
        };
        assert_eq!(track_download(&status, Some(5000), &dmg, fetch), Ok(()));
        assert_eq!(seen, (1000, Some(5000)));
    }

    #[test]
    fn a_failed_download_gives_its_reason() {
        let dir = TempFolder::new("download-failed");
        let status = downloading();
        let result = track_download(&status, Some(5000), &dir.0.join("Harness.dmg"), || Err("Could not reach GitHub".into()));
        assert_eq!(result, Err("Could not reach GitHub".into()));
        assert_eq!(progress(&status), (0, Some(5000)));
    }

    #[test]
    fn a_download_leaves_a_state_that_is_no_longer_updating_alone() {
        let dir = TempFolder::new("download-moved-on");
        let dmg = dir.0.join("Harness.dmg");
        let status = Mutex::new(State::Restarting { version: "1.3.0".into() });
        assert_eq!(track_download(&status, Some(5000), &dmg, || write_dmg(&dmg, 1)), Ok(()));
        assert!(matches!(&*status.lock().unwrap(), State::Restarting { .. }));
    }

    #[test]
    fn only_a_sha256_checksum_is_known() {
        assert_eq!(expected_sha256("sha256:ab12"), Ok("ab12"));
        assert_eq!(expected_sha256("md5:ab12"), Err("Unknown kind of checksum: md5:ab12".into()));
    }

    #[test]
    fn a_checksum_matches_in_either_case_and_only_the_same_one() {
        assert!(sha256_matches("ab12cd  /tmp/Harness.dmg\n", "ab12cd"));
        assert!(sha256_matches("ab12cd  /tmp/Harness.dmg\n", "AB12CD"));
        assert!(sha256_matches("AB12CD  /tmp/Harness.dmg\n", "ab12cd"));
        assert!(!sha256_matches("ab12ce  /tmp/Harness.dmg\n", "ab12cd"));
        assert!(!sha256_matches("ab12ce  /tmp/Harness.dmg\n", "AB12CD"));
        assert!(!sha256_matches("", "ab12cd"));
    }

    /// A fresh folder under the temp folder, removed on drop.
    struct TempFolder(PathBuf);

    impl TempFolder {
        fn new(label: &str) -> Self {
            let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
            let dir = std::env::temp_dir().join(format!("harness-update-test-{label}-{}-{nanos}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            TempFolder(dir)
        }
    }

    impl Drop for TempFolder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn app_folder(path: &Path, text: &str) {
        std::fs::create_dir_all(path.join("Contents")).unwrap();
        std::fs::write(path.join("Contents/version"), text).unwrap();
    }

    // ditto, plutil and codesign exist only on macOS, the one platform that updates itself.
    #[cfg(target_os = "macos")]
    #[test]
    fn the_swap_puts_the_new_app_in_place_and_leaves_no_copies() {
        let root = TempFolder::new("swap");
        let parent = root.0.join("Applications");
        let installed = parent.join("Harness.app");
        let new = root.0.join("mount/Harness.app");
        app_folder(&installed, "1.2.0");
        app_folder(&new, "1.3.0");
        std::fs::write(installed.join("Contents/only-in-old"), "").unwrap();

        let mut scratch = Scratch::new().unwrap();
        assert_eq!(swap_in(&new, &installed, &parent, "1.3.0", &mut scratch), Ok(()));
        assert!(scratch.staged.is_none());

        assert_eq!(std::fs::read_to_string(installed.join("Contents/version")).unwrap(), "1.3.0");
        assert!(!installed.join("Contents/only-in-old").exists());
        assert_eq!(std::fs::read_to_string(new.join("Contents/version")).unwrap(), "1.3.0");
        let left: Vec<_> = std::fs::read_dir(&parent).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert_eq!(left, vec![std::ffi::OsString::from("Harness.app")]);
    }

    #[test]
    fn the_app_and_its_folder_must_both_be_writable() {
        use std::os::unix::fs::PermissionsExt;
        let root = TempFolder::new("writable");
        let parent = root.0.join("Applications");
        let installed = parent.join("Harness.app");
        app_folder(&installed, "1.2.0");
        assert_eq!(writable_parent(&installed), Ok(parent.as_path()));

        let refused = format!(
            "Harness cannot update itself because it is not in a folder you can change ({}). Move it to Applications.",
            parent.display()
        );
        std::fs::set_permissions(&installed, std::fs::Permissions::from_mode(0o555)).unwrap();
        assert_eq!(writable_parent(&installed), Err(refused.clone()));
        std::fs::set_permissions(&installed, std::fs::Permissions::from_mode(0o755)).unwrap();
        std::fs::set_permissions(&parent, std::fs::Permissions::from_mode(0o555)).unwrap();
        assert_eq!(writable_parent(&installed), Err(refused));
        std::fs::set_permissions(&parent, std::fs::Permissions::from_mode(0o755)).unwrap();

        assert_eq!(writable_parent(Path::new("/")), Err("Harness is not in a folder.".into()));
    }

    #[test]
    fn the_downloads_checksum_is_checked_with_shasum() {
        let root = TempFolder::new("checksum");
        let dmg = root.0.join("Harness.dmg");
        std::fs::write(&dmg, "hello").unwrap();
        let hello = "sha256:2CF24DBA5FB0A30E26E83B2AC5B9E29E1B161E5C1FA7425E73043362938B9824";
        assert_eq!(verify_checksum(&dmg, hello, "1.3.0"), Ok(()));
        assert_eq!(verify_checksum(&dmg, &hello.to_lowercase(), "1.3.0"), Ok(()));
        assert_eq!(
            verify_checksum(&dmg, "sha256:00", "1.3.0"),
            Err("The download of version 1.3.0 was damaged: its checksum does not match.".into())
        );
        assert_eq!(verify_checksum(&dmg, "md5:00", "1.3.0"), Err("Unknown kind of checksum: md5:00".into()));
    }

    #[cfg(target_os = "macos")]
    fn info_plist(app: &Path, identifier: &str, version: &str) {
        std::fs::create_dir_all(app.join("Contents")).unwrap();
        let plist = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\"><dict>\
             <key>CFBundleIdentifier</key><string>{identifier}</string>\
             <key>CFBundleShortVersionString</key><string>{version}</string></dict></plist>\n"
        );
        std::fs::write(app.join("Contents/Info.plist"), plist).unwrap();
    }

    // ditto, plutil and codesign exist only on macOS, the one platform that updates itself.
    #[cfg(target_os = "macos")]
    #[test]
    fn the_download_must_hold_a_signed_harness_of_that_version() {
        let root = TempFolder::new("verify");
        let app = root.0.join("Harness.app");
        assert_eq!(verify_app(&app, "1.3.0"), Err("The download of version 1.3.0 does not contain Harness.".into()));

        let different = Err("The download of version 1.3.0 contains a different app or version.".to_string());
        info_plist(&app, "com.example.other", "1.3.0");
        assert_eq!(verify_app(&app, "1.3.0"), different);
        info_plist(&app, IDENTIFIER, "1.2.0");
        assert_eq!(verify_app(&app, "1.3.0"), different);

        info_plist(&app, IDENTIFIER, "1.3.0");
        let unsigned = verify_app(&app, "1.3.0");
        assert!(
            unsigned.as_ref().is_err_and(|e| e.starts_with("The app in the download of version 1.3.0 is damaged: ")),
            "{unsigned:?}"
        );
    }

    #[test]
    fn a_failed_copy_keeps_the_installed_app() {
        let root = TempFolder::new("copy-fails");
        let parent = root.0.join("Applications");
        let installed = parent.join("Harness.app");
        app_folder(&installed, "1.2.0");

        let mut scratch = Scratch::new().unwrap();
        let missing = root.0.join("mount/Harness.app");
        let result = swap_in(&missing, &installed, &parent, "1.3.0", &mut scratch);
        assert!(result.as_ref().is_err_and(|e| e.starts_with("Could not copy version 1.3.0: ")), "{result:?}");
        drop(scratch);

        assert_eq!(std::fs::read_to_string(installed.join("Contents/version")).unwrap(), "1.2.0");
        let left: Vec<_> = std::fs::read_dir(&parent).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert_eq!(left, vec![std::ffi::OsString::from("Harness.app")]);
    }
}
