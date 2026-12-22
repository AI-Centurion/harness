//! Gives an app opened from Finder or the Dock the PATH of the user's login shell. macOS starts such an
//! app with only /usr/bin:/bin:/usr/sbin:/sbin, so `tmux`, `gh`, `claude`, `cargo` or `node` would not be found, and
//! the agents' shells, which take their PATH from the app, could not run them either. No Tauri.

use harness_core::search_path::{with_cargo, with_dir};
use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const START: &str = "__HARNESS_PATH_START__";
const END: &str = "__HARNESS_PATH_END__";
/// How long the login shell may take: one loading nvm or a large framework can take several seconds.
const DEADLINE: Duration = Duration::from_secs(10);

/// Sets PATH to the login shell's, unless the app was started from a terminal, whose PATH it keeps with only
/// ~/.cargo/bin added when it exists. The lookup runs on every other start, a restart after an update too, so a PATH
/// that fell back once is not handed on. Call before any other thread starts: it changes the process environment.
pub fn fix() {
    let current = std::env::var("PATH").unwrap_or_default();
    let home = std::env::var("HOME").unwrap_or_default();
    let path = if std::io::stdin().is_terminal() {
        with_cargo(&current, &home, |d| Path::new(d).is_dir())
    } else {
        resolve(current, login_shell_path(DEADLINE), Path::new(&home))
    };
    std::env::set_var("PATH", path);
}

/// The PATH to run with: `login`, the login shell's, or else `current`; then the folders installers and tools put
/// programs in (`install_dirs`, `tool_dirs`) that exist and are missing, after it, so the shell's own choices (its
/// Node, say) come first. A tool's folder is added even when the shell succeeded: rustup's installer adds
/// `~/.cargo/bin` only to profiles the user may have replaced since.
fn resolve(current: String, login: Option<String>, home: &Path) -> String {
    let dirs = install_dirs().into_iter().chain(tool_dirs(home));
    dirs.filter(|d| Path::new(d).is_dir())
        .fold(login.unwrap_or(current), |path, dir| with_dir(&path, &dir))
}

/// Where Homebrew (Apple Silicon, then Intel) and Claude Code's own installer put their programs.
pub fn install_dirs() -> [String; 3] {
    let home = std::env::var("HOME").unwrap_or_default();
    [
        "/opt/homebrew/bin".to_string(),
        "/usr/local/bin".to_string(),
        format!("{home}/.local/bin"),
    ]
}

/// Where rustup, nvm (its newest Node), Bun, Deno and Go put their programs under `home`.
fn tool_dirs(home: &Path) -> Vec<String> {
    let mut dirs = vec![home.join(".cargo/bin")];
    dirs.extend(newest_nvm_node(home));
    dirs.extend([
        home.join(".bun/bin"),
        home.join(".deno/bin"),
        home.join("go/bin"),
    ]);
    dirs.into_iter()
        .map(|d| d.to_string_lossy().into_owned())
        .collect()
}

/// The `bin` folder of the newest Node nvm installed under `home`, by version number; None without one.
fn newest_nvm_node(home: &Path) -> Option<PathBuf> {
    let versions = home.join(".nvm/versions/node");
    let version = |name: &str| -> Option<Vec<u64>> {
        name.strip_prefix('v')?
            .split('.')
            .map(|n| n.parse().ok())
            .collect()
    };
    std::fs::read_dir(&versions)
        .ok()?
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter_map(|name| Some((version(&name)?, name)))
        .max()
        .map(|(_, name)| versions.join(name).join("bin"))
}

/// PATH as the user's login, interactive shell sets it, or None if the shell fails or takes longer than `deadline`.
fn login_shell_path(deadline: Duration) -> Option<String> {
    let shell = std::env::var("SHELL")
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "/bin/zsh".into());
    // printenv prints PATH with colons in every shell, fish included; the markers skip whatever the profile prints.
    let script = format!("echo {START}; /usr/bin/printenv PATH; echo {END}");
    // A file, not a pipe: a profile printing more than a pipe holds would block until the deadline, and a program it
    // leaves running in the background would hold a pipe open.
    let out_file =
        std::env::temp_dir().join(format!("harness-login-path-{}", uuid::Uuid::new_v4()));
    let out = std::fs::File::create(&out_file).ok()?;
    let child = Command::new(shell)
        .args(["-l", "-i", "-c", &script])
        .stdin(Stdio::null())
        .stdout(out)
        .stderr(Stdio::null())
        .spawn();
    let exited = child.is_ok_and(|child| exits_by(child, Instant::now() + deadline));
    let printed = std::fs::read(&out_file).unwrap_or_default();
    let _ = std::fs::remove_file(&out_file);
    let printed = String::from_utf8_lossy(&printed);
    let path = printed.split_once(START)?.1.split_once(END)?.0.trim();
    (exited && !path.is_empty()).then(|| path.to_string())
}

/// Whether `child` exits before `deadline`; killed if not. Polled rather than waited on in a thread: no other thread
/// may exist while PATH is set.
fn exits_by(mut child: std::process::Child, deadline: Instant) -> bool {
    loop {
        match child.try_wait() {
            Ok(Some(_)) => return true,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(20)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return false;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use std::sync::Mutex;

    /// SHELL is process-wide, so the tests that set it take turns.
    static SHELL_VAR: Mutex<()> = Mutex::new(());

    /// Runs `login_shell_path` with SHELL set to `shell`, or to a script with `body` when `shell` is None.
    fn with_shell(shell: Option<&str>, body: &str) -> Option<String> {
        with_shell_by(shell, body, DEADLINE).0
    }

    /// `with_shell` with the deadline `deadline`, and how long the shell took.
    fn with_shell_by(
        shell: Option<&str>,
        body: &str,
        deadline: Duration,
    ) -> (Option<String>, Duration) {
        let _turn = SHELL_VAR.lock().unwrap_or_else(|e| e.into_inner());
        let script =
            std::env::temp_dir().join(format!("harness-fake-shell-{}", uuid::Uuid::new_v4()));
        std::fs::write(&script, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        let saved = std::env::var_os("SHELL");
        std::env::set_var("SHELL", shell.unwrap_or(script.to_str().unwrap()));
        let started = Instant::now();
        let path = login_shell_path(deadline);
        let took = started.elapsed();
        match saved {
            Some(s) => std::env::set_var("SHELL", s),
            None => std::env::remove_var("SHELL"),
        }
        let _ = std::fs::remove_file(&script);
        (path, took)
    }

    #[test]
    fn reads_path_between_the_markers_from_a_login_interactive_shell() {
        let body = r#"[ "$1 $2 $3" = "-l -i -c" ] || exit 1
echo "profile noise"
PATH="/x/bin:/y/bin" exec /bin/sh -c "$4""#;
        assert_eq!(with_shell(None, body).as_deref(), Some("/x/bin:/y/bin"));
    }

    #[test]
    fn an_empty_path_is_none() {
        assert_eq!(
            with_shell(None, &format!("echo {START}; echo '  '; echo {END}")),
            None
        );
    }

    #[test]
    fn output_without_both_markers_is_none() {
        assert_eq!(with_shell(None, "echo /usr/bin"), None);
        assert_eq!(
            with_shell(None, &format!("echo {START}; echo /usr/bin")),
            None
        );
    }

    #[test]
    fn a_slow_profile_still_gives_its_path() {
        assert!(
            DEADLINE > Duration::from_secs(3),
            "loading nvm can take longer than 3 seconds"
        );
        let body = format!("sleep 0.3; echo {START}; echo /nvm/bin:/usr/bin; echo {END}");
        assert_eq!(
            with_shell(None, &body).as_deref(),
            Some("/nvm/bin:/usr/bin")
        );
    }

    #[test]
    fn a_profile_printing_more_than_a_pipe_holds_still_gives_its_path() {
        let body = format!("head -c 200000 /dev/zero | tr '\\0' x; echo; echo {START}; echo /cargo/bin; echo {END}");
        // Through a pipe, the shell would block on its full output until the deadline, and give None.
        assert_eq!(with_shell(None, &body).as_deref(), Some("/cargo/bin"));
    }

    #[test]
    fn a_shell_that_cannot_start_is_none() {
        assert_eq!(with_shell(Some("/nonexistent/harness-shell"), ""), None);
    }

    #[test]
    fn a_shell_slower_than_the_deadline_is_killed_and_none() {
        let body = format!("echo {START}; echo /usr/bin; echo {END}; exec sleep 10");
        let (path, took) = with_shell_by(None, &body, Duration::from_millis(500));
        assert_eq!(path, None);
        assert!(
            took >= Duration::from_millis(500) && took < Duration::from_secs(3),
            "{took:?}"
        );
    }

    #[test]
    fn an_empty_shell_falls_back_to_zsh() {
        let path = with_shell(Some(""), "");
        if !Path::new("/bin/zsh").exists() {
            return assert_eq!(path, None); // Linux CI has no zsh.
        }
        let path = path.expect("zsh prints a PATH");
        assert!(
            path.split(':').any(|d| d == "/usr/bin" || d == "/bin"),
            "{path}"
        );
    }

    /// A new empty folder for test `name`, standing in for the home folder.
    fn home(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "harness-shell-path-{name}-{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn the_login_path_comes_first_and_the_tools_folders_after_it() {
        let home = home("login");
        std::fs::create_dir_all(home.join(".cargo/bin")).unwrap();
        let path = resolve("/usr/bin".into(), Some("/login/bin".into()), &home);
        assert!(path.starts_with("/login/bin:"), "{path}");
        assert!(
            path.ends_with(&format!(":{}", home.join(".cargo/bin").display())),
            "{path}"
        );
        assert!(!path.contains("/usr/bin"), "{path}");
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn without_the_login_path_the_tools_folders_that_exist_are_added() {
        let home = home("fallback");
        for dir in [".cargo/bin", ".nvm/versions/node/v26.6.0/bin", "go/bin"] {
            std::fs::create_dir_all(home.join(dir)).unwrap();
        }
        let path = resolve("/usr/bin:/bin".into(), None, &home);
        let dirs: Vec<&str> = path.split(':').collect();
        assert_eq!(dirs[..2], ["/usr/bin", "/bin"]);
        let h = home.to_string_lossy();
        assert!(
            dirs.ends_with(
                &[
                    &format!("{h}/.cargo/bin"),
                    &format!("{h}/.nvm/versions/node/v26.6.0/bin"),
                    &format!("{h}/go/bin")
                ]
                .map(String::as_str)
            ),
            "{path}"
        );
        assert!(!path.contains(".bun"), "{path}");
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn an_empty_path_gets_no_leading_colon_and_a_folder_already_there_is_not_repeated() {
        let home = home("empty");
        std::fs::create_dir_all(home.join(".cargo/bin")).unwrap();
        let cargo = home.join(".cargo/bin").to_string_lossy().into_owned();
        let path = resolve(String::new(), None, &home);
        assert!(!path.starts_with(':'), "{path}");
        assert_eq!(resolve(path.clone(), None, &home), path);
        assert_eq!(path.split(':').filter(|d| *d == cargo).count(), 1, "{path}");
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn the_newest_nvm_node_is_picked_by_version_number_not_by_name() {
        let home = home("nvm");
        assert_eq!(newest_nvm_node(&home), None);
        for v in ["v9.1.0", "v26.6.0", "v26.10.1", "system", "vX"] {
            std::fs::create_dir_all(home.join(".nvm/versions/node").join(v)).unwrap();
        }
        assert_eq!(
            newest_nvm_node(&home),
            Some(home.join(".nvm/versions/node/v26.10.1/bin"))
        );
        let _ = std::fs::remove_dir_all(&home);
    }
}
