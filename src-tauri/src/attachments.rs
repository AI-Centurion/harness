//! Images added to a message, on the phone or at the Mac: each is saved here as a file, and the message carries the
//! file's path, which Claude Code reads as an image. The bytes come from the network (remote.rs `attach`) or the
//! window (`save_attachment` in main.rs); both end in `save`, which decides the type from the leading bytes and
//! names the file itself, never from anything the sender says.

use std::fs::{DirBuilder, OpenOptions, Permissions};
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use tauri::{AppHandle, Manager};

/// The largest image accepted, in bytes. remote.rs caps a phone's request body at this too.
pub const MAX: usize = 10 * 1024 * 1024;
pub const TOO_LARGE: &str = "This image is larger than 10 MB.";
const NOT_IMAGE: &str = "This file is not an image Harness can send. Use a PNG, JPEG, GIF or WebP image.";
/// Files older than this are deleted when the app starts.
const KEEP: Duration = Duration::from_secs(7 * 24 * 60 * 60);

fn dir(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(crate::commands::settings::data_dir(app)?.join("attachments"))
}

/// The file extension for the image formats Claude Code reads, from the file's leading bytes.
fn extension(b: &[u8]) -> Option<&'static str> {
    if b.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("png")
    } else if b.starts_with(&[0xff, 0xd8, 0xff]) {
        Some("jpg")
    } else if b.starts_with(b"GIF87a") || b.starts_with(b"GIF89a") {
        Some("gif")
    } else if b.len() >= 12 && b.starts_with(b"RIFF") && &b[8..12] == b"WEBP" {
        Some("webp")
    } else {
        None
    }
}

/// Saves an image as `<uuid>.<extension>`, readable only by this user, and returns its absolute path.
pub fn save(app: &AppHandle, bytes: &[u8]) -> Result<String, String> {
    if bytes.len() > MAX {
        return Err(TOO_LARGE.into());
    }
    let ext = extension(bytes).ok_or(NOT_IMAGE)?;
    let dir = dir(app)?;
    let fail = |e: std::io::Error| format!("Could not save the image on the Mac: {e}");
    DirBuilder::new().recursive(true).mode(0o700).create(&dir).map_err(fail)?;
    // `mode` applies only to a folder it creates.
    std::fs::set_permissions(&dir, Permissions::from_mode(0o700)).map_err(fail)?;
    let path = dir.join(format!("{}.{ext}", uuid::Uuid::new_v4()));
    let written = OpenOptions::new().write(true).create_new(true).mode(0o600).open(&path).and_then(|mut f| f.write_all(bytes));
    if let Err(e) = written {
        let _ = std::fs::remove_file(&path);
        return Err(fail(e));
    }
    Ok(path.to_string_lossy().into_owned())
}

/// A saved image as a `data:` URL, for a sent message in an agent's history. `name` is the file name alone
/// (`<uuid>.png`), so nothing outside the attachments folder can be named.
pub fn read(app: &AppHandle, name: &str) -> Result<String, String> {
    read_in(&dir(app)?, name)
}

/// `read` with the attachments folder given.
fn read_in(dir: &Path, name: &str) -> Result<String, String> {
    if name.is_empty() || name.contains('/') || name.contains("..") {
        return Err("Not a saved image's name.".into());
    }
    data_url(&std::fs::read(dir.join(name)).map_err(|_| GONE.to_string())?)
}

const GONE: &str = "This image is no longer on the Mac.";
const NOT_CLAUDE_IMAGE: &str = "Not an image Claude Code saved.";

/// An image file's bytes as a `data:` URL, if they are an image Claude Code reads.
fn data_url(bytes: &[u8]) -> Result<String, String> {
    let mime = match extension(bytes).ok_or(NOT_IMAGE)? {
        "jpg" => "jpeg",
        ext => ext,
    };
    Ok(format!("data:image/{mime};base64,{}", crate::git::base64(bytes)))
}

/// An image Claude Code saved when one was pasted into it, as a `data:` URL. Its transcript records the image as
/// `[Image: source: /private/tmp/claude-<uid>/<project>/<session>/images/<n>.png]`; only a path of that shape is
/// read. The folder is a temporary one, so the file may be gone.
pub fn read_claude_image(path: &str) -> Result<String, String> {
    read_cached(Path::new("/private/tmp"), path)
}

/// `read_claude_image` with the temporary folder given; `/tmp/…` stands for it too.
fn read_cached(tmp: &Path, path: &str) -> Result<String, String> {
    if path.contains("..") {
        return Err(NOT_CLAUDE_IMAGE.into());
    }
    let p = Path::new(path);
    let rest = p.strip_prefix(tmp).or_else(|_| p.strip_prefix("/tmp")).map_err(|_| NOT_CLAUDE_IMAGE)?;
    let image_ext = p.extension().and_then(|e| e.to_str()).is_some_and(|e| ["png", "jpg", "gif", "webp"].contains(&e));
    let in_images = p.parent().and_then(Path::file_name).is_some_and(|n| n == "images");
    if !is_claude_dir(rest) || !image_ext || !in_images {
        return Err(NOT_CLAUDE_IMAGE.into());
    }
    // A link could point anywhere: the file it resolves to must still be in a `claude-<uid>` folder.
    let real = std::fs::canonicalize(tmp.join(rest)).map_err(|_| GONE)?;
    let real_tmp = std::fs::canonicalize(tmp).map_err(|_| GONE)?;
    if !real.strip_prefix(&real_tmp).is_ok_and(is_claude_dir) {
        return Err(NOT_CLAUDE_IMAGE.into());
    }
    data_url(&std::fs::read(&real).map_err(|_| GONE)?)
}

/// A path inside the temporary folder whose first part is Claude Code's `claude-<uid>` folder.
fn is_claude_dir(rest: &Path) -> bool {
    let mut parts = rest.components();
    let first = parts.next().and_then(|c| c.as_os_str().to_str());
    let uid = first.and_then(|f| f.strip_prefix("claude-"));
    uid.is_some_and(|u| !u.is_empty() && u.bytes().all(|b| b.is_ascii_digit())) && parts.next().is_some()
}

/// Splits a message into the saved images it carries, each a line that is exactly the path of a file in the
/// attachments folder (src/App.tsx `withImages` adds them), and the rest of its text, for `tmux::send` to paste the
/// images on their own.
pub fn split(app: &AppHandle, text: &str) -> Result<(Vec<String>, String), String> {
    let dir = dir(app)?;
    // `parent` is lexical, so a line with `..` in it never counts.
    let (images, rest): (Vec<&str>, Vec<&str>) = text.lines().partition(|l| {
        let p = Path::new(l);
        p.parent() == Some(dir.as_path()) && p.is_file()
    });
    Ok((images.into_iter().map(String::from).collect(), rest.join("\n").trim_end().to_string()))
}

/// A path `save` returned: a file in the attachments folder.
pub fn is_saved(app: &AppHandle, path: &str) -> bool {
    let p = Path::new(path);
    dir(app).is_ok_and(|d| p.parent() == Some(d.as_path()) && p.is_file())
}

/// Deletes saved images older than `KEEP`, except those a queue item holds; best effort.
pub fn clean(app: &AppHandle) {
    let Ok(keep) = crate::with_db(&app.state::<crate::Db>(), crate::db::queue_images) else { return };
    let Ok(entries) = dir(app).and_then(|d| std::fs::read_dir(d).map_err(|e| e.to_string())) else { return };
    let old = |m: std::fs::Metadata| m.is_file() && m.modified().is_ok_and(|t| SystemTime::now().duration_since(t).is_ok_and(|age| age > KEEP));
    for entry in entries.flatten() {
        if entry.metadata().is_ok_and(old) && !keep.iter().any(|k| Path::new(k) == entry.path()) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fresh attachments folder in the temp folder.
    fn scratch() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("harness-attachments-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn read_in_gives_each_image_type_as_a_data_url() {
        let dir = scratch();
        for (bytes, url) in [
            (&b"\x89PNG\r\n\x1a\n"[..], "data:image/png;base64,iVBORw0KGgo="),
            (&[0xff, 0xd8, 0xff][..], "data:image/jpeg;base64,/9j/"),
            (&b"GIF87a"[..], "data:image/gif;base64,R0lGODdh"),
            (&b"GIF89a"[..], "data:image/gif;base64,R0lGODlh"),
            (&b"RIFF\0\0\0\0WEBP"[..], "data:image/webp;base64,UklGRgAAAABXRUJQ"),
        ] {
            std::fs::write(dir.join("i.img"), bytes).unwrap();
            assert_eq!(read_in(&dir, "i.img").unwrap(), url);
        }
    }

    #[test]
    fn read_in_refuses_a_file_that_is_not_an_image() {
        let dir = scratch();
        for bytes in [&b""[..], b"\x89PNG\r\n\x1a", &[0xff, 0xd8], b"GIF88a", b"RIFF\0\0\0\0WEB", b"RIFF\0\0\0\0AVI ", b"RIFX\0\0\0\0WEBP"] {
            std::fs::write(dir.join("f"), bytes).unwrap();
            assert_eq!(read_in(&dir, "f").unwrap_err(), NOT_IMAGE, "{bytes:?}");
        }
    }

    #[test]
    fn read_in_reports_a_missing_image() {
        assert_eq!(read_in(&scratch(), "gone.png").unwrap_err(), GONE);
    }

    #[test]
    fn read_in_refuses_names_that_could_leave_the_folder() {
        let dir = scratch();
        std::fs::write(dir.join("x..y"), b"GIF89a").unwrap();
        std::fs::create_dir(dir.join("sub")).unwrap();
        std::fs::write(dir.join("sub/a.gif"), b"GIF89a").unwrap();
        for name in ["", "sub/a.gif", "..", "x..y"] {
            assert_eq!(read_in(&dir, name).unwrap_err(), "Not a saved image's name.", "{name:?}");
        }
    }

    /// A temporary folder holding `claude-501/proj/session/images/1.png`, a PNG; returns the folder and the image's path.
    fn claude_tmp() -> (PathBuf, String) {
        let tmp = scratch();
        let images = tmp.join("claude-501/-Users-will-proj/session-1/images");
        std::fs::create_dir_all(&images).unwrap();
        std::fs::write(images.join("1.png"), b"\x89PNG\r\n\x1a\n").unwrap();
        let path = images.join("1.png").to_string_lossy().into_owned();
        (tmp, path)
    }

    #[test]
    fn read_cached_gives_a_claude_image_as_a_data_url() {
        let (tmp, path) = claude_tmp();
        assert_eq!(read_cached(&tmp, &path).unwrap(), "data:image/png;base64,iVBORw0KGgo=");
    }

    #[test]
    fn read_cached_reports_a_cleared_image() {
        let (tmp, path) = claude_tmp();
        std::fs::remove_file(&path).unwrap();
        assert_eq!(read_cached(&tmp, &path).unwrap_err(), GONE);
    }

    #[test]
    fn read_cached_refuses_paths_outside_claudes_images() {
        let (tmp, _) = claude_tmp();
        let t = tmp.to_string_lossy();
        std::fs::write(tmp.join("1.png"), b"\x89PNG\r\n\x1a\n").unwrap();
        std::fs::create_dir_all(tmp.join("other/images")).unwrap();
        std::fs::write(tmp.join("other/images/1.png"), b"\x89PNG\r\n\x1a\n").unwrap();
        std::fs::write(tmp.join("claude-501/-Users-will-proj/session-1/images/1.txt"), b"\x89PNG\r\n\x1a\n").unwrap();
        std::os::unix::fs::symlink(tmp.join("1.png"), tmp.join("claude-501/-Users-will-proj/session-1/images/2.png")).unwrap();
        for path in [
            format!("{t}/claude-501/-Users-will-proj/session-1/images/../../../1.png"),
            format!("{t}/claude-501/-Users-will-proj/session-1/images/..png"),
            format!("{t}/1.png"),
            format!("{t}/other/images/1.png"),
            format!("{t}/claude-x/proj/session-1/images/1.png"),
            format!("{t}/claude-501/-Users-will-proj/session-1/images/1.txt"),
            format!("{t}/claude-501/-Users-will-proj/session-1/1.png"),
            format!("{t}/claude-501/-Users-will-proj/session-1/images/2.png"),
            "/Users/will/claude-501/p/s/images/1.png".into(),
            "relative/claude-501/p/s/images/1.png".into(),
        ] {
            assert_eq!(read_cached(&tmp, &path).unwrap_err(), NOT_CLAUDE_IMAGE, "{path}");
        }
    }

    #[test]
    fn read_cached_refuses_a_claude_image_that_is_not_an_image() {
        let (tmp, path) = claude_tmp();
        std::fs::write(&path, b"not an image").unwrap();
        assert_eq!(read_cached(&tmp, &path).unwrap_err(), NOT_IMAGE);
    }
}
