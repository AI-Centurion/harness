//! Image files shown in diffs and the file viewer: read from the local repository when it has them, Git LFS pointers
//! swapped for the image they stand for, and turned into `data:` URLs.

use super::*;

/// Whether `path` names a file shown as an image: PNG, JPEG, GIF, WebP or SVG.
pub fn is_image_path(path: &str) -> bool {
    let ext = path
        .rsplit_once('.')
        .map_or(String::new(), |(_, e)| e.to_ascii_lowercase());
    ["png", "jpg", "jpeg", "gif", "webp", "svg"].contains(&ext.as_str())
}

/// The image file at `path` with `bytes` as a `data:` URL: an SVG by its name and its `<svg` tag, any other type by its
/// bytes (`data_url`). Refused over `IMAGE_MAX`. An SVG in an `<img>` runs no scripts.
pub fn image_data_url(path: &str, bytes: &[u8]) -> Result<String, String> {
    if bytes.len() > IMAGE_MAX {
        return Err(format!("The image is larger than {} MB.", IMAGE_MAX >> 20));
    }
    if path.to_ascii_lowercase().ends_with(".svg") {
        if !String::from_utf8_lossy(bytes).contains("<svg") {
            return Err("The file is not an SVG image.".into());
        }
        return Ok(format!("data:image/svg+xml;base64,{}", base64(bytes)));
    }
    data_url(bytes)
}

/// Whether `reference` is a full commit id, which names the same file here as on GitHub.
fn is_commit_id(reference: &str) -> bool {
    matches!(reference.len(), 40 | 64) && reference.bytes().all(|b| b.is_ascii_hexdigit())
}

/// The bytes of `path` at commit `reference` in the repository at `cwd`, if `reference` is a commit id this repository
/// has and `path` passes `repo_path_ok`; None otherwise, so a branch name is always read from GitHub, where a stale
/// local branch cannot answer for it.
pub(super) fn local_blob(cwd: &Path, reference: &str, path: &str) -> Option<Vec<u8>> {
    if !is_commit_id(reference) || !repo_path_ok(path) {
        return None;
    }
    run_bytes(
        "git",
        cwd,
        &["cat-file", "blob", &format!("{reference}:{path}")],
    )
    .ok()
}

/// The `sha256` object id a Git LFS pointer file names, or None if `bytes` are not one.
pub(super) fn lfs_oid(bytes: &[u8]) -> Option<&str> {
    let text = std::str::from_utf8(bytes.get(..1024).unwrap_or(bytes)).ok()?;
    if !text.starts_with("version https://git-lfs.github.com/spec/") {
        return None;
    }
    let oid = text
        .lines()
        .find_map(|l| l.strip_prefix("oid sha256:"))?
        .trim();
    (oid.len() == 64 && oid.bytes().all(|b| b.is_ascii_hexdigit())).then_some(oid)
}

/// `bytes`, or, when they are a Git LFS pointer, the file it stands for from the LFS store of the repository at `dir`.
pub fn lfs_resolved(dir: &Path, bytes: Vec<u8>) -> Result<Vec<u8>, String> {
    let Some(oid) = lfs_oid(&bytes) else {
        return Ok(bytes);
    };
    let missing = || "This Git LFS image has not been downloaded here.".to_string();
    let common = run(
        "git",
        dir,
        &["rev-parse", "--path-format=absolute", "--git-common-dir"],
    )
    .map_err(|_| missing())?;
    let object = Path::new(common.trim())
        .join("lfs/objects")
        .join(&oid[..2])
        .join(&oid[2..4])
        .join(oid);
    std::fs::read(object).map_err(|_| missing())
}
