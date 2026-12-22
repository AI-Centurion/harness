//! Images and text files read from a pull request.

use super::*;

/// Largest image `pull_request_image` returns.
pub const IMAGE_MAX: usize = 10 << 20;

/// The `(owner, repo, ref, path)` of a file a GitHub image link points at, or None for any other link:
/// `https://github.com/OWNER/REPO/blob/REF/PATH`, `.../raw/REF/PATH` or `https://raw.githubusercontent.com/OWNER/REPO/REF/PATH`,
/// with a query or fragment ignored. REF is one segment (a commit or a branch without `/`); every segment is letters, digits,
/// `-`, `_`, `.` or `%20`, and none is `.` or `..`, so the path can only name a file in that repository.
pub(super) fn image_link(url: &str) -> Option<(&str, &str, &str, String)> {
    let url = url.split(['?', '#']).next()?;
    let (host, rest) = url.strip_prefix("https://")?.split_once('/')?;
    let seg: Vec<&str> = rest.split('/').collect();
    let ok = |s: &str| {
        !s.is_empty()
            && s != "."
            && s != ".."
            && s.replace("%20", "")
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
    };
    if !seg.iter().copied().all(ok) {
        return None;
    }
    let (owner, repo, reference, path) = match (host, seg.as_slice()) {
        ("github.com", [o, r, "blob" | "raw", f, path @ ..]) if !path.is_empty() => {
            (*o, *r, *f, path)
        }
        ("raw.githubusercontent.com", [o, r, f, path @ ..]) if !path.is_empty() => {
            (*o, *r, *f, path)
        }
        _ => return None,
    };
    Some((owner, repo, reference, path.join("/")))
}

/// A PNG, JPEG, GIF or WebP image in the GitHub repository of `cwd`, as a `data:` URL, fetched with `gh` and so with the user's
/// GitHub sign-in, for a pull request description's image links. Any link `image_link` refuses, or one into another repository,
/// is refused before `gh` runs. SVG is not shown.
pub fn pull_request_image(cwd: &Path, url: &str) -> Result<String, String> {
    let refused =
        || "Only PNG, JPEG, GIF and WebP files stored in this repository are shown.".to_string();
    let (owner, repo, reference, path) = image_link(url).ok_or_else(refused)?;
    let ext = path.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    if !["png", "jpg", "jpeg", "gif", "webp"].contains(&ext.as_str()) {
        return Err(refused());
    }
    let this = run(
        "gh",
        cwd,
        &[
            "repo",
            "view",
            "--json",
            "nameWithOwner",
            "--jq",
            ".nameWithOwner",
        ],
    )?;
    if !this.trim().eq_ignore_ascii_case(&format!("{owner}/{repo}")) {
        return Err(refused());
    }
    let endpoint = format!("repos/{owner}/{repo}/contents/{path}?ref={reference}");
    let bytes = run_bytes(
        "gh",
        cwd,
        &["api", "-H", "Accept: application/vnd.github.raw", &endpoint],
    )?;
    if bytes.len() > IMAGE_MAX {
        return Err(format!("The image is larger than {} MB.", IMAGE_MAX >> 20));
    }
    data_url(&bytes)
}

/// Largest text file `pull_request_text` returns.
pub(super) const TEXT_MAX: usize = 2 << 20;

/// Whether `reference` can name a commit or branch: letters, digits, `-`, `_`, `.` and `/`, with no empty, `.` or `..` part.
pub(super) fn reference_ok(reference: &str) -> bool {
    reference.split('/').all(|s| {
        !s.is_empty()
            && s != "."
            && s != ".."
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
    })
}

/// Whether `path` names a file inside a repository: relative, with no empty, `.` or `..` part and no control character.
pub(super) fn repo_path_ok(path: &str) -> bool {
    path.split('/')
        .all(|s| !s.is_empty() && s != "." && s != "..")
        && !path.chars().any(char::is_control)
}

/// `s` percent-encoded but for letters, digits, `-`, `_`, `.` and `~`, so it reaches GitHub's API as one URL part
/// (and `gh` sees no `{owner}`-style placeholder in it).
pub(super) fn percent_encode(s: &str) -> String {
    s.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

/// The bytes of `path` at commit or branch `reference` in the GitHub repository of `cwd`, fetched with `gh` and so with
/// the user's GitHub sign-in. A reference or path that `reference_ok` or `repo_path_ok` refuses is refused before `gh` runs.
pub(super) fn repo_file(cwd: &Path, reference: &str, path: &str) -> Result<Vec<u8>, String> {
    if !reference_ok(reference) || !repo_path_ok(path) {
        return Err("Not a file in this repository.".into());
    }
    let path = path
        .split('/')
        .map(percent_encode)
        .collect::<Vec<_>>()
        .join("/");
    let endpoint = format!(
        "repos/{{owner}}/{{repo}}/contents/{path}?ref={}",
        percent_encode(reference)
    );
    run_bytes(
        "gh",
        cwd,
        &["api", "-H", "Accept: application/vnd.github.raw", &endpoint],
    )
}

/// A pull request's text file at `reference`, for the document view of a Markdown file; bytes that are not UTF-8 show as �.
pub fn pull_request_text(cwd: &Path, reference: &str, path: &str) -> Result<String, String> {
    let bytes = repo_file(cwd, reference, path)?;
    if bytes.len() > TEXT_MAX {
        return Err(format!("The file is larger than {} MB.", TEXT_MAX >> 20));
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// A PNG, JPEG, GIF, WebP or SVG file at commit or branch `reference`, as a `data:` URL: an image file in a pull
/// request's or a branch's diff, or one a Markdown file in it links to. A commit this repository has is read here, so a
/// branch that was never pushed shows too; anything else comes from GitHub. A Git LFS pointer shows the image it stands for.
pub fn pull_request_file_image(cwd: &Path, reference: &str, path: &str) -> Result<String, String> {
    if !is_image_path(path) {
        return Err("Only PNG, JPEG, GIF, WebP and SVG files are shown.".into());
    }
    let bytes = match local_blob(cwd, reference, path) {
        Some(bytes) => bytes,
        None => repo_file(cwd, reference, path)?,
    };
    image_data_url(path, &lfs_resolved(cwd, bytes)?)
}

/// An image's bytes as a `data:` URL, its type read from the bytes, not the name.
pub fn data_url(bytes: &[u8]) -> Result<String, String> {
    let mime = match bytes {
        [0x89, b'P', b'N', b'G', ..] => "image/png",
        [0xFF, 0xD8, 0xFF, ..] => "image/jpeg",
        [b'G', b'I', b'F', b'8', ..] => "image/gif",
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => "image/webp",
        _ => return Err("The file is not a PNG, JPEG, GIF or WebP image.".into()),
    };
    Ok(format!("data:{mime};base64,{}", base64(bytes)))
}

pub fn base64(bytes: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n = ((c[0] as u32) << 16)
            | ((*c.get(1).unwrap_or(&0) as u32) << 8)
            | (*c.get(2).unwrap_or(&0) as u32);
        for i in 0..4 {
            out.push(if i <= c.len() {
                A[((n >> (18 - 6 * i)) & 63) as usize] as char
            } else {
                '='
            });
        }
    }
    out
}
