//! The update's steps up to the download: the release, the version shown, the folder and the .dmg asset.

use super::*;

/// Installs release `shown` in place of the running app, whose files stay open until it quits. By its tag, not
/// /releases/latest: GitHub caches that for a minute, so right after a release it can still name the running version.
pub(super) fn update(app: &AppHandle, shown: &str) -> Result<(), Stop> {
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
pub(super) fn fetch_release(version: &str) -> Result<serde_json::Value, String> {
    let answer = curl(&[
        "--max-time",
        "30",
        "--header",
        "Accept: application/vnd.github+json",
        &release_url(version),
    ])?;
    serde_json::from_slice(&answer)
        .map_err(|e| format!("GitHub's answer about version {version} could not be read: {e}"))
}

pub(super) fn release_url(version: &str) -> String {
    format!("{RELEASE_TAGS}{version}")
}

/// The release's version, without its "v", when it is `shown` and newer than `running`.
pub(super) fn shown_version<'a>(
    release: &'a serde_json::Value,
    shown: &str,
    running: [u64; 3],
) -> Result<&'a str, String> {
    let tag = release["tag_name"].as_str().unwrap_or_default();
    let version = tag.strip_prefix('v').unwrap_or(tag);
    if version != shown {
        return Err(format!(
            "GitHub answered with release \"{tag}\" when asked for version {shown}."
        ));
    }
    let parsed = parse(version)
        .ok_or_else(|| format!("The release \"{tag}\" is not named as a version."))?;
    if parsed <= running {
        return Err(format!(
            "Version {version} is not newer than the running one."
        ));
    }
    Ok(version)
}

/// The folder holding the installed app, when both it and the app can be changed.
pub(super) fn writable_parent(installed: &Path) -> Result<&Path, String> {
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
pub(super) fn dmg_asset<'a>(
    release: &'a serde_json::Value,
    version: &str,
) -> Result<(&'a str, Option<u64>, Option<&'a str>), Stop> {
    let asset = release["assets"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|a| a["name"].as_str().is_some_and(|n| n.ends_with("_aarch64.dmg")))
        .ok_or_else(|| Stop::Later(format!("The download of version {version} for this Mac is not ready yet. Try again in a minute.")))?;
    let url = asset["browser_download_url"]
        .as_str()
        .filter(|u| u.starts_with(DOWNLOADS))
        .ok_or_else(|| {
            Stop::Failed(format!(
                "Version {version}'s download is not on this project's release page."
            ))
        })?;
    Ok((url, asset["size"].as_u64(), asset["digest"].as_str()))
}
