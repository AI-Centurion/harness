//! Screenshots for `file_issue`: the images pasted into the issue reporter's conversation are committed to the
//! `issue-images` branch of the signed-in account's fork of HARNESS_REPO and linked in the issue's body by their raw
//! URL. `gh issue create --attach` is not used: it needs write access to HARNESS_REPO, which most reporters lack.

use super::*;

/// The fork's branch that holds the images, with no history shared with main.
const BRANCH: &str = "issue-images";
const NOT_A_LIST: &str =
    "images must be a list of the paths of images pasted in this conversation.";

/// The `images` argument, each an image pasted in this conversation (`attachments::pasted_image`); none when absent.
pub(super) fn image_paths(app: &AppHandle, args: &Value) -> Result<Vec<PathBuf>, String> {
    match &args["images"] {
        Value::Null => Ok(Vec::new()),
        Value::Array(list) => list
            .iter()
            .map(|v| crate::attachments::pasted_image(app, v.as_str().ok_or(NOT_A_LIST)?))
            .collect(),
        _ => Err(NOT_A_LIST.into()),
    }
}

/// Pushes `images` to BRANCH of the fork, made or reused, of `gh`'s signed-in account, and gives back the Markdown
/// that shows them.
pub(super) fn publish(images: &[PathBuf]) -> Result<String, String> {
    let (_, fork) = fork_harness()?;
    let dir = std::env::temp_dir().join(format!("harness-issue-images-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).map_err(|e| format!("Could not make {}: {e}", dir.display()))?;
    let pushed = push(
        &dir,
        &format!("https://github.com/{fork}.git"),
        images,
        &stamp(),
    );
    let _ = std::fs::remove_dir_all(&dir);
    Ok(markdown(
        &fork,
        &pushed.map_err(|e| format!("Could not push the screenshots to {fork}: {e}"))?,
    ))
}

/// In the empty folder `dir`, commits `images` to BRANCH on top of the one at `url`, if there is one, so the images
/// already there stay, and pushes it. Gives back the names the images were committed under.
fn push(dir: &Path, url: &str, images: &[PathBuf], stamp: &str) -> Result<Vec<String>, String> {
    start_on_branch(dir, url)?;
    let names = names(stamp, images);
    for (image, name) in images.iter().zip(&names) {
        std::fs::copy(image, dir.join(name))
            .map_err(|e| format!("Could not copy {}: {e}", image.display()))?;
    }
    let add: Vec<&str> = ["add", "--"]
        .into_iter()
        .chain(names.iter().map(String::as_str))
        .collect();
    git(dir, &add)?;
    git(
        dir,
        &[
            "-c",
            "user.name=Harness",
            "-c",
            "user.email=harness@users.noreply.github.com",
            "commit",
            "-q",
            "-m",
            "Screenshots for an issue filed from Harness",
        ],
    )?;
    git(
        dir,
        &["push", "-q", url, &format!("HEAD:refs/heads/{BRANCH}")],
    )?;
    Ok(names)
}

/// Makes `dir` a repository on BRANCH, starting from the one at `url` when it has it.
fn start_on_branch(dir: &Path, url: &str) -> Result<(), String> {
    git(dir, &["init", "-q", &format!("--initial-branch={BRANCH}")])?;
    if !git(dir, &["ls-remote", "--heads", url, BRANCH])?
        .trim()
        .is_empty()
    {
        git(dir, &["fetch", "-q", "--depth=1", url, BRANCH])?;
        // Leaves the earlier images in the index, so the commit keeps them, without writing them to `dir`.
        git(dir, &["reset", "-q", "FETCH_HEAD"])?;
    }
    Ok(())
}

/// Runs git in `dir`, signing in to GitHub with `gh`'s credentials only, never asking.
fn git(dir: &Path, args: &[&str]) -> Result<String, String> {
    let helper = [
        "-c",
        "credential.helper=",
        "-c",
        "credential.helper=!gh auth git-credential",
    ];
    git::run("git", dir, &[&helper[..], args].concat())
}

/// The time now in milliseconds, which makes each filing's names unique.
fn stamp() -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    now.as_millis().to_string()
}

/// `<stamp>-<n>.<extension>` for each image, numbered from 1.
fn names(stamp: &str, images: &[PathBuf]) -> Vec<String> {
    let ext = |p: &PathBuf| {
        p.extension()
            .and_then(|e| e.to_str())
            .unwrap_or("png")
            .to_string()
    };
    images
        .iter()
        .enumerate()
        .map(|(i, p)| format!("{stamp}-{}.{}", i + 1, ext(p)))
        .collect()
}

/// One `![screenshot N](raw URL)` line for each name on BRANCH of `fork`.
fn markdown(fork: &str, names: &[String]) -> String {
    let line = |(i, name): (usize, &String)| {
        format!(
            "![screenshot {}](https://raw.githubusercontent.com/{fork}/{BRANCH}/{name})",
            i + 1
        )
    };
    names
        .iter()
        .enumerate()
        .map(line)
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests;
