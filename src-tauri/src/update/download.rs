//! Downloading the .dmg, and checking its checksum.

use super::*;

/// Downloads `url` to `dmg`, showing its size on disk in the upgrade button's fill as it grows.
pub(super) fn download_dmg(
    app: &AppHandle,
    url: &str,
    size: Option<u64>,
    dmg: &Path,
) -> Result<(), String> {
    let dmg_arg = dmg
        .to_str()
        .ok_or("The temporary folder's name is not text.")?;
    let status = &app.state::<Updates>().inner().0;
    track_download(status, size, dmg, || {
        curl(&[
            "--max-time",
            "600",
            "--max-filesize",
            MAX_DMG,
            "--output",
            dmg_arg,
            url,
        ])
    })
}

/// Runs `fetch`, which writes `dmg`, and records `dmg`'s size on disk in `status` every 250 ms while it runs, and once
/// more when it ends: a download quicker than a sample would otherwise leave the fill part way while it is installed.
pub(super) fn track_download(
    status: &Mutex<State>,
    size: Option<u64>,
    dmg: &Path,
    fetch: impl FnOnce() -> Result<Vec<u8>, String>,
) -> Result<(), String> {
    let record = || {
        let got = std::fs::metadata(dmg).map_or(0, |m| m.len());
        if let State::Updating {
            downloaded,
            size: total,
            ..
        } = &mut *status.lock().unwrap_or_else(|e| e.into_inner())
        {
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
pub(super) fn verify_checksum(dmg: &Path, digest: &str, version: &str) -> Result<(), String> {
    let expected = expected_sha256(digest)?;
    let shasum_output = run(Command::new("/usr/bin/shasum").args(["-a", "256"]).arg(dmg))?;
    if !sha256_matches(&shasum_output, expected) {
        return Err(format!(
            "The download of version {version} was damaged: its checksum does not match."
        ));
    }
    Ok(())
}

/// The hex digest in GitHub's "sha256:<hex>".
pub(super) fn expected_sha256(digest: &str) -> Result<&str, String> {
    digest
        .strip_prefix("sha256:")
        .ok_or_else(|| format!("Unknown kind of checksum: {digest}"))
}

/// Whether `shasum`'s output, "<hex>  <path>", starts with `expected`, in either case.
pub(super) fn sha256_matches(shasum_output: &str, expected: &str) -> bool {
    shasum_output
        .split_whitespace()
        .next()
        .is_some_and(|s| s.eq_ignore_ascii_case(expected))
}
