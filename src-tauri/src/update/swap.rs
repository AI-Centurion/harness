//! Mounting the .dmg, checking the app in it, and swapping it in for the installed one.

use super::*;

/// Attaches `dmg`, read-only, inside the scratch folder; returns the Harness.app path inside it.
pub(super) fn mount_dmg(
    scratch: &mut Scratch,
    dmg: &Path,
    version: &str,
) -> Result<PathBuf, String> {
    let mount = scratch.dir.join("mount");
    std::fs::create_dir(&mount).map_err(|e| e.to_string())?;
    run(Command::new("/usr/bin/hdiutil")
        .args([
            "attach",
            "-nobrowse",
            "-readonly",
            "-noautoopen",
            "-mountpoint",
        ])
        .arg(&mount)
        .arg(dmg))
    .map_err(|e| format!("The download of version {version} could not be opened: {e}"))?;
    scratch.mounted = true;
    Ok(mount.join("Harness.app"))
}

/// Fails unless `new` is a Harness.app folder of `version`, with a valid code signature.
pub(super) fn verify_app(new: &Path, version: &str) -> Result<(), String> {
    if !std::fs::symlink_metadata(new).is_ok_and(|m| m.is_dir()) {
        return Err(format!(
            "The download of version {version} does not contain Harness."
        ));
    }
    let plist = new.join("Contents/Info.plist");
    let key = |key: &str| {
        run(Command::new("/usr/bin/plutil")
            .args(["-extract", key, "raw", "-o", "-"])
            .arg(&plist))
    };
    if key("CFBundleIdentifier")?.trim() != IDENTIFIER
        || key("CFBundleShortVersionString")?.trim() != version
    {
        return Err(format!(
            "The download of version {version} contains a different app or version."
        ));
    }
    run(Command::new("/usr/bin/codesign")
        .args(["--verify", "--deep", "--strict"])
        .arg(new))
    .map_err(|e| format!("The app in the download of version {version} is damaged: {e}"))?;
    Ok(())
}

/// Puts a copy of `new` at `installed` and removes the app that was there. If the copy cannot be put in place, the old
/// app goes back; `scratch` removes a half-made copy.
pub(super) fn swap_in(
    new: &Path,
    installed: &Path,
    parent: &Path,
    version: &str,
    scratch: &mut Scratch,
) -> Result<(), String> {
    // Copied next to the installed app first, so the swap below is two renames within one folder.
    let name = installed
        .file_name()
        .ok_or("Harness is not in a folder.")?
        .to_string_lossy()
        .into_owned();
    let pid = std::process::id();
    let staged = parent.join(format!("{name}.new-{pid}"));
    let old = parent.join(format!("{name}.old-{pid}"));
    let _swap = SWAP.lock().unwrap_or_else(|e| e.into_inner());
    let _ = std::fs::remove_dir_all(&staged);
    scratch.staged = Some(staged.clone());
    run(Command::new("/usr/bin/ditto").arg(new).arg(&staged))
        .map_err(|e| format!("Could not copy version {version}: {e}"))?;
    std::fs::rename(installed, &old)
        .map_err(|e| format!("Could not move the installed Harness aside: {e}"))?;
    if let Err(e) = std::fs::rename(&staged, installed) {
        let _ = std::fs::rename(&old, installed);
        return Err(format!("Could not put version {version} in place: {e}"));
    }
    scratch.staged = None;
    // Removed now: this process keeps running from its open files, and anything it loads later from its bundle it
    // looks up by the installed path, which is the new version's from here on, not this folder.
    if let Err(e) = std::fs::remove_dir_all(&old) {
        eprintln!(
            "Harness could not remove the previous version at {}: {e}",
            old.display()
        );
    }
    Ok(())
}
