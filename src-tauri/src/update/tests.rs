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
    assert_eq!(release_url("0.263.0"), "https://api.github.com/repos/AI-Centurion/harness/releases/tags/v0.263.0");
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
    let notes = vec![Notes { version: "1.3.0".into(), items: whats_new("## What's new\n- fix: it"), published: None }];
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

/// Answers this thread's curl calls with `answer`; returns the arguments of each call.
fn fake_curl(answer: Result<&str, &str>) -> std::rc::Rc<std::cell::RefCell<Vec<Vec<String>>>> {
    let calls = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let log = calls.clone();
    let answer: Result<Vec<u8>, String> = answer.map(|a| a.as_bytes().to_vec()).map_err(String::from);
    FAKE_CURL.set(Some(Box::new(move |args: &[&str]| {
        log.borrow_mut().push(args.iter().map(|a| a.to_string()).collect());
        answer.clone()
    })));
    calls
}

#[test]
fn the_history_lists_every_published_release_newest_first_with_its_date_and_items() {
    let releases = json!([
        { "tag_name": "v0.3.9", "body": "no section", "published_at": "2026-01-01T00:00:00Z" },
        { "tag_name": "v0.10.0", "body": "## What's new\n- feat: ten (#10)\n- fix: eleven\n## Other\n- not this", "published_at": "2026-03-01T00:00:00Z" },
        { "tag_name": "0.4.0", "published_at": "2026-02-01T00:00:00Z" },
        { "tag_name": "v0.11.0", "draft": true, "body": "## What's new\n- draft" },
        { "tag_name": "v0.12.0", "prerelease": true, "body": "## What's new\n- pre" },
        { "tag_name": "v0.9", "body": "## What's new\n- not a version" },
        { "body": "## What's new\n- no tag" },
        { "tag_name": "v0.5.0", "draft": false, "prerelease": false, "body": "## What's new\n- five" },
    ])
    .to_string();
    let calls = fake_curl(Ok(&releases));
    assert_eq!(
        serde_json::to_value(history().unwrap()).unwrap(),
        json!([
            { "version": "0.10.0", "items": [{ "text": "feat: ten" }, { "text": "fix: eleven" }], "published": "2026-03-01T00:00:00Z" },
            { "version": "0.5.0", "items": [{ "text": "five" }] },
            { "version": "0.4.0", "items": [], "published": "2026-02-01T00:00:00Z" },
            { "version": "0.3.9", "items": [], "published": "2026-01-01T00:00:00Z" },
        ])
    );
    assert_eq!(*calls.borrow(), [["--max-time", "30", "--header", "Accept: application/vnd.github+json", ALL_RELEASES]]);
}

#[test]
fn the_history_says_why_github_gave_none() {
    fake_curl(Err("Could not reach GitHub: timed out"));
    assert_eq!(history().err(), Some("Could not reach GitHub: timed out".into()));
    fake_curl(Ok("<html>"));
    assert!(history().err().unwrap().starts_with("Could not read GitHub's answer: "));
    fake_curl(Ok("{}"));
    assert!(history().err().unwrap().starts_with("Could not read GitHub's answer: "));
}
