//! The app bundle, version parsing, curl, running tools, and the scratch folder.

use super::*;

/// The .app folder this process runs from.
pub(super) fn bundle() -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    exe.ancestors()
        .nth(3)
        .filter(|p| p.extension().is_some_and(|e| e == "app"))
        .map(Path::to_path_buf)
        .ok_or_else(|| "Harness is not running from an app, so it does not update itself.".into())
}

pub(super) fn writable(path: &Path) -> bool {
    std::ffi::CString::new(path.as_os_str().as_bytes()).is_ok_and(|p| unsafe { libc::access(p.as_ptr(), libc::W_OK) } == 0)
}

/// `[major, minor, patch]` of "1.2.3".
pub(super) fn parse(version: &str) -> Option<[u64; 3]> {
    let mut parts = version.split('.').map(|p| p.parse::<u64>().ok());
    let v = [parts.next()??, parts.next()??, parts.next()??];
    parts.next().is_none().then_some(v)
}

#[cfg(test)]
type FakeCurl = Box<dyn FnMut(&[&str]) -> Result<Vec<u8>, String>>;
#[cfg(test)]
thread_local! {
    /// A test's answer to `curl`, so none reaches GitHub.
    pub(super) static FAKE_CURL: std::cell::RefCell<Option<FakeCurl>> = const { std::cell::RefCell::new(None) };
}

/// HTTPS only, redirects included unless `--no-location` follows; `--disable` (first) skips the user's ~/.curlrc. The User-Agent names only the app.
pub(super) fn curl(args: &[&str]) -> Result<Vec<u8>, String> {
    #[cfg(test)]
    if let Some(out) = FAKE_CURL.with_borrow_mut(|f| f.as_mut().map(|f| f(args))) {
        return out;
    }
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
pub(super) fn run(cmd: &mut Command) -> Result<String, String> {
    let out = cmd.stdin(Stdio::null()).output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// A private temporary folder for one update; on drop, on success and on every failure, detaches the disk image and
/// removes the folder and any half-installed copy.
pub(super) struct Scratch {
    pub(super) dir: PathBuf,
    pub(super) mounted: bool,
    pub(super) staged: Option<PathBuf>,
}

impl Scratch {
    pub(super) fn new() -> Result<Self, String> {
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
