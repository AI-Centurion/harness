//! Files and folders only the user can read: the session and received files.

use std::io::Write;
use std::path::Path;

/// Writes `bytes` to `file` through a temporary file beside it, so that a crash leaves the old content whole.
pub fn write(file: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let partial = file.with_extension("part");
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut out = options.open(&partial)?;
    restrict(&partial, 0o600)?;
    out.write_all(bytes)?;
    out.sync_all()?;
    std::fs::rename(&partial, file)
}

/// Creates `folder` if needed, readable by the user only.
pub fn create_folder(folder: &Path) -> std::io::Result<()> {
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(folder)?;
    restrict(folder, 0o700)
}

/// Sets the access of a file or folder that may have been made before, with other access.
fn restrict(path: &Path, mode: u32) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode))
    }
    #[cfg(not(unix))]
    {
        let _ = (path, mode);
        Ok(())
    }
}

/// Removes a file; one that is already gone is no error, and other failures are logged.
pub fn remove_if_present(file: &Path) {
    match std::fs::remove_file(file) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            log::warn!("could not remove {}: {e}", file.display())
        }
        _ => {}
    }
}

/// Removes a folder and everything in it; one that is already gone is no error.
pub fn remove_folder_if_present(folder: &Path) {
    match std::fs::remove_dir_all(folder) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            log::warn!("could not remove {}: {e}", folder.display())
        }
        _ => {}
    }
}
