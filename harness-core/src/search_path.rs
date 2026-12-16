//! The PATH agents start with. rustup puts `cargo` in ~/.cargo/bin, and a login shell's PATH on macOS often lacks it,
//! so agents get the folder added when it exists. Used by the app at start (`shell_path::fix`) and for every tmux
//! command (`tmux::tmux`), as tmux starts a pane with the PATH of the command that asked for it. No Tauri.

use std::path::Path;

/// Whether `dir` is one of the folders in `path`.
pub fn contains(path: &str, dir: &str) -> bool {
    path.split(':').any(|d| d == dir)
}

/// `path` with `dir` at the end, unless `dir` is in it already.
pub fn with_dir(path: &str, dir: &str) -> String {
    match path {
        _ if contains(path, dir) => path.to_string(),
        "" => dir.to_string(),
        _ => format!("{path}:{dir}"),
    }
}

/// Where rustup installs `cargo` and `rustc` for the user whose home folder is `home`.
pub fn cargo_dir(home: &str) -> String {
    format!("{home}/.cargo/bin")
}

/// `path` with `home`'s ~/.cargo/bin at the end when `is_dir` says that folder exists.
pub fn with_cargo(path: &str, home: &str, is_dir: impl Fn(&str) -> bool) -> String {
    let cargo = cargo_dir(home);
    if is_dir(&cargo) { with_dir(path, &cargo) } else { path.to_string() }
}

/// This process's PATH with ~/.cargo/bin added when that folder exists.
pub fn for_agents() -> String {
    let path = std::env::var("PATH").unwrap_or_default();
    let home = std::env::var("HOME").unwrap_or_default();
    with_cargo(&path, &home, |d| Path::new(d).is_dir())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contains_matches_whole_folders_only() {
        assert!(contains("/a/bin:/b/bin", "/b/bin"));
        assert!(!contains("/a/bin:/b/bin2", "/b/bin"));
        assert!(!contains("", "/b/bin"));
    }

    #[test]
    fn with_dir_appends_a_missing_folder() {
        assert_eq!(with_dir("/usr/bin:/bin", "/x/bin"), "/usr/bin:/bin:/x/bin");
    }

    #[test]
    fn with_dir_leaves_a_folder_already_there() {
        assert_eq!(with_dir("/x/bin:/usr/bin", "/x/bin"), "/x/bin:/usr/bin");
    }

    #[test]
    fn with_dir_on_an_empty_path_is_the_folder() {
        assert_eq!(with_dir("", "/x/bin"), "/x/bin");
    }

    #[test]
    fn cargo_dir_is_under_home() {
        assert_eq!(cargo_dir("/Users/a"), "/Users/a/.cargo/bin");
    }

    #[test]
    fn with_cargo_appends_the_folder_when_it_exists() {
        assert_eq!(with_cargo("/usr/bin", "/h", |d| d == "/h/.cargo/bin"), "/usr/bin:/h/.cargo/bin");
    }

    #[test]
    fn with_cargo_does_not_append_the_folder_twice() {
        assert_eq!(with_cargo("/h/.cargo/bin:/usr/bin", "/h", |_| true), "/h/.cargo/bin:/usr/bin");
    }

    #[test]
    fn with_cargo_leaves_the_path_alone_when_the_folder_is_missing() {
        assert_eq!(with_cargo("/usr/bin", "/h", |_| false), "/usr/bin");
    }

    #[test]
    fn for_agents_keeps_the_process_path_and_adds_cargo_only_when_it_exists() {
        let path = std::env::var("PATH").unwrap_or_default();
        let cargo = cargo_dir(&std::env::var("HOME").unwrap_or_default());
        let agents = for_agents();
        assert!(agents.starts_with(&path), "{agents}");
        assert_eq!(contains(&agents, &cargo), contains(&path, &cargo) || Path::new(&cargo).is_dir());
    }
}
