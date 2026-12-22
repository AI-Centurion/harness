//! The backup repository: `REPO`, private on the user's GitHub account, cloned into the app's data folder. Each month
//! has a folder its daily backups overwrite, each a normal commit; the first backup of a new month squashes the
//! history into one commit holding the month folders and force-pushes it, so git keeps one copy per finished month.

use std::path::Path;

use crate::git;

/// The repository's name on the user's GitHub account.
pub(super) const REPO: &str = "harness-db-backup";
/// The branch the backups go to.
const BRANCH: &str = "main";
/// Who the backup commits are by, so a commit needs no git identity set up on this Mac.
const AUTHOR: [&str; 4] = [
    "-c",
    "user.name=Harness backup",
    "-c",
    "user.email=backup@harness.invalid",
];
/// The commits are never signed, as signing may ask for a passphrase no one is there to type at 3 am.
const NO_SIGNING: [&str; 2] = ["-c", "commit.gpgsign=false"];
/// gh gives git the user's GitHub sign-in for an HTTPS remote; an SSH remote ignores it.
const GH_CREDENTIALS: [&str; 4] = [
    "-c",
    "credential.helper=",
    "-c",
    "credential.helper=!gh auth git-credential",
];

const README: &str = "# Harness database backups\n\n\
Written by Harness once a day at 3 am: one folder per month, holding\n\n\
- `harness.plain.db.xz`: the database with its secrets blanked, an SQLite file compressed with xz;\n\
- `harness.db.xz.enc`: the whole database, compressed with xz, then encrypted with the backup key Harness showed when\n\
  backups were turned on.\n\n\
Neither holds the pull request pages Harness caches from GitHub. A folder last written by an older Harness holds\n\
`harness.plain.db` and `harness.db.enc` instead: the same two copies, not compressed.\n\n\
The encrypted file starts with a 56-byte header: `HARNESS-BACKUP-1`, then Argon2id's iterations, lanes and memory in KiB\n\
(each 4 bytes, big-endian), its 16-byte salt, and the 12-byte AES-256-GCM nonce. Argon2id turns the backup key into a\n\
32-byte AES key; the rest of the file is the AES-256-GCM ciphertext with the header as associated data, then the 16-byte tag.\n\
Decrypting it gives the .xz file.\n";

/// Creates `REPO` on GitHub when it does not exist yet, and clones it to `clone` when that is not a clone yet.
pub(super) fn ensure(clone: &Path) -> Result<(), String> {
    if clone.join(".git").is_dir() {
        return Ok(());
    }
    let parent = clone
        .parent()
        .ok_or("The backup folder has no parent folder.")?;
    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    if git::run("gh", parent, &["repo", "view", REPO, "--json", "name"]).is_err() {
        git::run(
            "gh",
            parent,
            &[
                "repo",
                "create",
                REPO,
                "--private",
                "--description",
                "Harness database backups",
            ],
        )
        .map_err(|e| format!("Could not create the {REPO} repository on GitHub: {e}"))?;
    }
    let _ = std::fs::remove_dir_all(clone);
    git::clone(REPO, clone).map_err(|e| format!("Could not clone {REPO}: {e}"))
}

/// Makes `month`'s folder (YYYY-MM) of the clone at `clone` hold `files` (each a file and the name it gets) and nothing
/// else, so a copy under a name no longer written does not stay; commits and pushes. When `month` has no folder yet and an earlier month has, squashes and force-pushes first.
pub(super) fn publish(clone: &Path, month: &str, files: &[(&Path, &str)]) -> Result<(), String> {
    if git(clone, &["rev-parse", "--verify", "--quiet", "HEAD"]).is_err() {
        git(
            clone,
            &["symbolic-ref", "HEAD", &format!("refs/heads/{BRANCH}")],
        )?;
    }
    let folder = clone.join(month);
    if !folder.exists() && !earlier_months(clone, month)?.is_empty() {
        squash(clone, month)?;
    }
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    for (file, name) in files {
        std::fs::copy(file, folder.join(name))
            .map_err(|e| format!("Could not copy {name} into the backup: {e}"))?;
    }
    std::fs::write(clone.join("README.md"), README).map_err(|e| e.to_string())?;
    commit(clone, &format!("Back up {month}"))?;
    push(clone, false)
}

/// The month folders (YYYY-MM) in `clone` other than `month`.
pub(super) fn earlier_months(clone: &Path, month: &str) -> Result<Vec<String>, String> {
    let entries = std::fs::read_dir(clone).map_err(|e| e.to_string())?;
    let mut months: Vec<String> = entries
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|n| n != month && is_month(n))
        .collect();
    months.sort();
    Ok(months)
}

fn is_month(name: &str) -> bool {
    let b = name.as_bytes();
    b.len() == 7
        && b[4] == b'-'
        && b.iter()
            .enumerate()
            .all(|(i, c)| i == 4 || c.is_ascii_digit())
}

/// Replaces the history with one commit holding what is there now, the earlier months, and force-pushes it.
fn squash(clone: &Path, month: &str) -> Result<(), String> {
    git(clone, &["checkout", "--orphan", "harness-squash"])?;
    commit(clone, &format!("Monthly backups before {month}"))?;
    git(clone, &["branch", "-M", BRANCH])?;
    push(clone, true)
}

/// Commits everything in `clone`; nothing when nothing changed.
fn commit(clone: &Path, message: &str) -> Result<(), String> {
    git(clone, &["add", "-A"])?;
    if git(clone, &["diff", "--cached", "--quiet"]).is_ok()
        && git(clone, &["rev-parse", "--verify", "--quiet", "HEAD"]).is_ok()
    {
        return Ok(());
    }
    git(
        clone,
        &[
            &AUTHOR[..],
            &NO_SIGNING[..],
            &["commit", "--quiet", "-m", message],
        ]
        .concat(),
    )
}

fn push(clone: &Path, force: bool) -> Result<(), String> {
    let refspec = format!("HEAD:{BRANCH}");
    let mut args = [
        &GH_CREDENTIALS[..],
        &["push", "--quiet", "origin", &refspec],
    ]
    .concat();
    if force {
        args.push("--force");
    }
    git(clone, &args).map_err(|e| format!("Could not push the backup to GitHub: {e}"))
}

fn git(clone: &Path, args: &[&str]) -> Result<(), String> {
    git::run("git", clone, args).map(drop)
}
