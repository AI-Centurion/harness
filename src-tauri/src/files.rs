//! The Markdown files in a session's folder and Claude Code's CLAUDE.md files, listed and read for the session panel. No Tauri.

use std::io::Read;
use std::path::{Path, PathBuf};

use serde::Serialize;

/// The most of a file that is read; the rest is cut off.
const MAX_BYTES: u64 = 256 * 1024;

fn is_markdown(name: &str) -> bool {
    !name.starts_with('.') && name.to_lowercase().ends_with(".md")
}

/// A file shown under Important files: its row label and absolute path.
#[derive(Serialize)]
pub struct Entry {
    label: String,
    path: String,
}

fn is_file(path: &Path) -> bool {
    // symlink_metadata does not follow links, so a link out of the folder is never listed.
    std::fs::symlink_metadata(path).is_ok_and(|m| m.is_file())
}

/// The Markdown files directly in `dir`, sorted by name, then `dir/.claude/CLAUDE.md` and
/// `home/.claude/CLAUDE.md` when they exist.
pub fn list(dir: &Path, home: &Path) -> Result<Vec<Entry>, String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .map_err(|e| e.to_string())?
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| is_markdown(n))
        .collect();
    names.sort();
    let mut entries: Vec<Entry> = names
        .into_iter()
        .map(|n| Entry {
            path: dir.join(&n).to_string_lossy().into_owned(),
            label: n,
        })
        .collect();
    for (label, path) in [
        (".claude/CLAUDE.md", dir.join(".claude/CLAUDE.md")),
        ("CLAUDE.md (global)", home.join(".claude/CLAUDE.md")),
    ] {
        let path = path.to_string_lossy().into_owned();
        // A session in the home folder would otherwise list the global file twice.
        if is_file(Path::new(&path)) && !entries.iter().any(|e| e.path == path) {
            entries.push(Entry {
                label: label.into(),
                path,
            });
        }
    }
    Ok(entries)
}

#[derive(Serialize)]
pub struct File {
    pub text: String,
    /// True when the file is longer than `MAX_BYTES` and `text` stops there.
    truncated: bool,
}

/// Reads `path` if it is one of the files `list` gives for `dir` or one of `added` (the files added under
/// Important files, checked against the project's folders when added), so the webview cannot read arbitrary paths.
pub fn read(dir: &Path, home: &Path, added: &[String], path: &str) -> Result<File, String> {
    if !added.iter().any(|a| a == path) && !list(dir, home)?.iter().any(|e| e.path == path) {
        return Err(format!(
            "{path} is not one of the session's important files, or no longer exists."
        ));
    }
    read_capped(Path::new(path))
}

/// Reads `path` if it is a file inside one of `contexts`.
pub fn read_inside(path: &Path, contexts: &[String]) -> Result<File, String> {
    let real = inside(path, contexts)?;
    if !real.is_file() {
        return Err(format!("{} is not a file.", path.display()));
    }
    read_capped(&real)
}

/// The image file at `path`, a PNG, JPEG, GIF, WebP or SVG inside one of `contexts`, as a `data:` URL (git.rs
/// `image_data_url`); a Git LFS pointer shows the image it stands for, if it is downloaded.
pub fn read_image_inside(path: &Path, contexts: &[String]) -> Result<String, String> {
    let real = inside(path, contexts)?;
    let name = real.to_string_lossy();
    if !real.is_file() || !crate::git::is_image_path(&name) {
        return Err(format!("{} is not an image file.", path.display()));
    }
    let mut bytes = Vec::new();
    std::fs::File::open(&real)
        .and_then(|f| {
            f.take(crate::git::IMAGE_MAX as u64 + 1)
                .read_to_end(&mut bytes)
        })
        .map_err(|e| format!("Could not read {}: {e}", path.display()))?;
    let bytes = crate::git::lfs_resolved(real.parent().unwrap_or(&real), bytes)?;
    crate::git::image_data_url(&name, &bytes)
}

/// The GitHub page of `path` (git.rs `github_blob_url`) if it is inside one of `contexts`; None when its repository is not on GitHub.
pub fn github_url_inside(path: &Path, contexts: &[String]) -> Result<Option<String>, String> {
    Ok(crate::git::github_blob_url(&inside(path, contexts)?))
}

fn read_capped(path: &Path) -> Result<File, String> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .and_then(|f| f.take(MAX_BYTES + 1).read_to_end(&mut bytes))
        .map_err(|e| format!("Could not read {}: {e}", path.display()))?;
    let truncated = bytes.len() as u64 > MAX_BYTES;
    bytes.truncate(MAX_BYTES as usize);
    Ok(File {
        text: String::from_utf8_lossy(&bytes).into_owned(),
        truncated,
    })
}

/// A file or folder in the Add an important file dialog.
#[derive(Serialize)]
pub struct DirEntry {
    name: String,
    path: String,
    dir: bool,
}

/// `path` with links and `..` resolved, if that lies inside one of `contexts` (also resolved); the check that keeps
/// the webview from listing or adding paths outside the project's folders.
pub fn inside(path: &Path, contexts: &[String]) -> Result<PathBuf, String> {
    let real = path
        .canonicalize()
        .map_err(|e| format!("{}: {e}", path.display()))?;
    if contexts
        .iter()
        .filter_map(|c| Path::new(c).canonicalize().ok())
        .any(|c| real.starts_with(c))
    {
        Ok(real)
    } else {
        Err(format!(
            "{} is not inside a folder of the project's context.",
            path.display()
        ))
    }
}

fn hidden(name: &str, dir: bool) -> bool {
    matches!(name, ".git" | "node_modules" | "target")
        || (dir && name.starts_with('.') && name != ".claude")
}

/// The names among `names` in `dir` that git ignores; none outside a repository or if git fails.
fn ignored(dir: &Path, names: &[String]) -> Vec<String> {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let Ok(mut child) = Command::new("git")
        .args(["check-ignore", "-z", "--stdin"])
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    else {
        return Vec::new();
    };
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(names.join("\0").as_bytes());
    }
    let Ok(out) = child.wait_with_output() else {
        return Vec::new();
    };
    String::from_utf8_lossy(&out.stdout)
        .split('\0')
        .filter(|n| !n.is_empty())
        .map(String::from)
        .collect()
}

/// The folders, then the files, of `dir`, by name, if `dir` is inside one of `contexts`. Leaves out `.git`,
/// `node_modules`, `target`, dot-folders but `.claude`, what git ignores, and links that lead out of the contexts.
pub fn browse(dir: &Path, contexts: &[String]) -> Result<Vec<DirEntry>, String> {
    let real = inside(dir, contexts)?;
    let mut entries: Vec<DirEntry> = std::fs::read_dir(&real)
        .map_err(|e| e.to_string())?
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            let target = inside(&e.path(), contexts).ok()?;
            let dir = target.is_dir();
            (!hidden(&name, dir)).then(|| DirEntry {
                path: real.join(&name).to_string_lossy().into_owned(),
                name,
                dir,
            })
        })
        .collect();
    // A trailing slash, so patterns for folders only (`build/`) match.
    let key = |e: &DirEntry| {
        if e.dir {
            format!("{}/", e.name)
        } else {
            e.name.clone()
        }
    };
    let ignored = ignored(&real, &entries.iter().map(key).collect::<Vec<_>>());
    entries.retain(|e| !ignored.contains(&key(e)));
    entries.sort_by(|a, b| b.dir.cmp(&a.dir).then_with(|| a.name.cmp(&b.name)));
    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    #[test]
    fn browse_stays_inside_the_contexts() {
        let root = std::env::temp_dir().join(format!("harness-browse-{}", uuid::Uuid::new_v4()));
        let ctx = root.join("ctx");
        let outside = root.join("outside");
        std::fs::create_dir_all(ctx.join("sub")).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(outside.join("secret.md"), "").unwrap();
        std::fs::write(ctx.join("sub/a.md"), "").unwrap();
        symlink(&outside, ctx.join("out")).unwrap();
        symlink(outside.join("secret.md"), ctx.join("secret.md")).unwrap();
        let contexts = [ctx.to_string_lossy().into_owned()];

        assert!(
            browse(&outside, &contexts).is_err(),
            "a folder outside the contexts"
        );
        assert!(
            browse(&ctx.join("../outside"), &contexts).is_err(),
            "a .. escape"
        );
        assert!(
            browse(&ctx.join("out"), &contexts).is_err(),
            "a symlink out of the context"
        );
        let names: Vec<String> = browse(&ctx, &contexts)
            .unwrap()
            .into_iter()
            .map(|e| e.name)
            .collect();
        assert_eq!(names, ["sub"], "links out of the context are not listed");
        let names: Vec<String> = browse(&ctx.join("sub"), &contexts)
            .unwrap()
            .into_iter()
            .map(|e| e.name)
            .collect();
        assert_eq!(names, ["a.md"]);
        assert!(read_inside(&ctx.join("sub/a.md"), &contexts).is_ok());
        assert!(
            read_inside(&outside.join("secret.md"), &contexts).is_err(),
            "a file outside the contexts"
        );
        assert!(
            read_inside(&ctx.join("secret.md"), &contexts).is_err(),
            "a symlink out of the context"
        );
        assert!(
            read_inside(&ctx.join("sub"), &contexts).is_err(),
            "a folder"
        );
        std::fs::write(ctx.join("a.png"), [0x89, b'P', b'N', b'G']).unwrap();
        std::fs::write(outside.join("b.png"), [0x89, b'P', b'N', b'G']).unwrap();
        assert_eq!(
            read_image_inside(&ctx.join("a.png"), &contexts).unwrap(),
            "data:image/png;base64,iVBORw=="
        );
        assert!(
            read_image_inside(&outside.join("b.png"), &contexts).is_err(),
            "an image outside the contexts"
        );
        assert!(read_image_inside(&ctx.join("sub/a.md"), &contexts)
            .unwrap_err()
            .ends_with("a.md is not an image file."));
        std::fs::remove_dir_all(&root).unwrap();
    }

    fn git(dir: &Path, args: &[&str]) {
        let out = std::process::Command::new("git")
            .args([
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@t",
                "-c",
                "init.defaultBranch=main",
                "-c",
                "commit.gpgsign=false",
            ])
            .args(args)
            .current_dir(dir)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    #[test]
    fn github_url_inside_links_only_files_inside_the_contexts() {
        let root =
            std::env::temp_dir().join(format!("harness-github-url-{}", uuid::Uuid::new_v4()));
        let ctx = root.join("ctx");
        std::fs::create_dir_all(&ctx).unwrap();
        std::fs::write(ctx.join("a.md"), "a").unwrap();
        std::fs::write(root.join("secret.md"), "s").unwrap();
        git(&ctx, &["init", "-q"]);
        git(&ctx, &["add", "."]);
        git(&ctx, &["commit", "-qm", "a"]);
        git(&ctx, &["update-ref", "refs/remotes/origin/main", "main"]);
        git(
            &ctx,
            &[
                "symbolic-ref",
                "refs/remotes/origin/HEAD",
                "refs/remotes/origin/main",
            ],
        );
        let contexts = [ctx.to_string_lossy().into_owned()];

        assert_eq!(
            github_url_inside(&ctx.join("a.md"), &contexts),
            Ok(None),
            "no origin remote"
        );
        git(
            &ctx,
            &["remote", "add", "origin", "git@github.com:acme/widgets.git"],
        );
        assert_eq!(
            github_url_inside(&ctx.join("a.md"), &contexts)
                .unwrap()
                .as_deref(),
            Some("https://github.com/acme/widgets/blob/main/a.md")
        );
        let err = github_url_inside(&root.join("secret.md"), &contexts).unwrap_err();
        assert!(
            err.ends_with("secret.md is not inside a folder of the project's context."),
            "{err}"
        );
        std::fs::remove_dir_all(&root).unwrap();
    }
}
