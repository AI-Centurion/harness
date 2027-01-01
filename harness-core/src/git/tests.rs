use super::*;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

mod pull_requests;
mod pull_request_pages;
mod pr_comments;
mod remote_names;
mod sweep;
mod take_slot;
mod pool_upkeep;
mod leftover_work;
mod checks;
mod merge_block;
mod branch_cleanup;
mod cleanup_trees;
mod repo_search;
mod github_owners;
mod diff_parse;
mod pr_files;
mod file_image;
mod branch_diff;
mod pr_diff;
mod merged_changes;
mod github_blob;
mod shallow_copy;
mod issues;
mod screenshots;
mod open_question;
mod pr_actions;
mod comment_threads;

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@t", "-c", "init.defaultBranch=main", "-c", "commit.gpgsign=false"])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// A fresh repository with one commit on `main`, in a folder of its own under the temp dir.
fn repo(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("harness-git-test-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let dir = root.join("repo");
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "-q"]);
    std::fs::write(dir.join("a.txt"), "a\n").unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-qm", "a"]);
    dir
}

fn commit(dir: &Path, file: &str, text: &str) -> String {
    std::fs::write(dir.join(file), text).unwrap();
    git(dir, &["add", file]);
    git(dir, &["commit", "-qm", file]);
    git(dir, &["rev-parse", "HEAD"])
}

/// A linked working tree on a new branch `b`, with `.DS_Store` files where Finder leaves them.
fn worktree_with_ds_store(dir: &Path) -> PathBuf {
    let wt = dir.parent().unwrap().join("wt");
    git(dir, &["worktree", "add", "-q", "-b", "b", wt.to_str().unwrap()]);
    std::fs::create_dir_all(wt.join("sub")).unwrap();
    std::fs::write(wt.join(".DS_Store"), "x").unwrap();
    std::fs::write(wt.join("sub/.DS_Store"), "x").unwrap();
    wt
}

/// A repository whose `origin/main` is its `main`, with a working tree on branch `b` at `main` that has `.DS_Store` files.
fn sweep_repo_setup(name: &str) -> (PathBuf, PathBuf) {
    let dir = repo(name);
    git(&dir, &["update-ref", "refs/remotes/origin/main", "main"]);
    git(&dir, &["symbolic-ref", "refs/remotes/origin/HEAD", "refs/remotes/origin/main"]);
    let wt = worktree_with_ds_store(&dir);
    (dir, wt)
}

/// Sweeps `dir` as if a day had passed, with nothing in use and no open pull requests unless `in_use`/`open_pr` say so.
fn sweep_after(dir: &Path, later: Duration, in_use: bool, open_pr: bool) -> Vec<String> {
    sweep_repo(dir, &[dir.to_path_buf()], SystemTime::now() + later, &|_| Ok(in_use), &|_| Ok(open_pr))
}

const DAY: Duration = Duration::from_secs(25 * 3600);

fn branch_exists(dir: &Path, branch: &str) -> bool {
    Command::new("git").args(["rev-parse", "--verify", "--quiet", &format!("refs/heads/{branch}")]).current_dir(dir).output().unwrap().status.success()
}

/// A repository as `sweep_repo_setup` makes it, and the folder its slots go in.
fn slot_setup(name: &str) -> (PathBuf, PathBuf) {
    let (dir, _) = sweep_repo_setup(name);
    let root = dir.parent().unwrap().join("slots");
    (dir, root)
}

const NONE_HELD: &dyn Fn(&Path) -> Option<String> = &|_| None;
const PLAIN: Need = Need { size: 4, grow: false, disk: false, free: None, agent: None };

/// Takes a slot of `root` for `dir` with `checkout`, where `held` names the slots sessions hold; panics on a wait.
fn take(dir: &Path, root: &Path, checkout: Checkout, held: &dyn Fn(&Path) -> Option<String>) -> PathBuf {
    match take_slot(dir, root, checkout, PLAIN, held, &|_| Ok(())).unwrap() {
        Take::Got(p) => p,
        Take::Wait(why) | Take::DiskFull(why) => panic!("waits: {why}"),
    }
}

/// Holds every slot taken through it, as the queue does.
struct Holds(std::cell::RefCell<Vec<PathBuf>>);
impl Holds {
    fn held(&self, p: &Path) -> Option<String> {
        self.0.borrow().contains(&super::real(p)).then(|| format!("#{}", p.display()))
    }
    fn take(&self, dir: &Path, root: &Path, branch: &str, need: Need) -> Take {
        take_slot(dir, root, Checkout::Branch(branch), need, &|p| self.held(p), &|p| {
            self.0.borrow_mut().push(super::real(p));
            Ok(())
        })
        .unwrap()
    }
}

/// Puts the fake `gh` first on PATH, once for the test process.
fn fake_gh_on_path() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let bin = std::env::temp_dir().join(format!("harness-fake-gh-{}", std::process::id()));
        std::fs::create_dir_all(&bin).unwrap();
        let script = "#!/bin/sh\nd=$(git rev-parse --git-common-dir)\necho \"$*\" >> \"$d/gh-calls\"\n\
case \"$2\" in -X) f=gh-delete ;; *) f=gh-ref ;; esac\n[ -f \"$d/$f\" ] || { echo \"fake gh: no $f\" >&2; exit 1; }\n. \"$d/$f\"\n";
        std::fs::write(bin.join("gh"), script).unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(bin.join("gh"), std::fs::Permissions::from_mode(0o755)).unwrap();
        let path = std::env::var("PATH").unwrap_or_default();
        std::env::set_var("PATH", format!("{}:{path}", bin.display()));
    });
}

/// What the fake `gh` answers in `dir`: `tip` for the branch's tip on GitHub, `delete` for deleting it.
fn gh_answers(dir: &Path, tip: &str, delete: &str) {
    std::fs::write(dir.join(".git/gh-ref"), tip).unwrap();
    std::fs::write(dir.join(".git/gh-delete"), delete).unwrap();
}

fn gh_calls(dir: &Path) -> Vec<String> {
    std::fs::read_to_string(dir.join(".git/gh-calls")).unwrap_or_default().lines().map(String::from).collect()
}

const GH_REF: &str = "api repos/{owner}/{repo}/git/ref/heads/b --jq .object.sha";
const GH_DELETE: &str = "api -X DELETE repos/{owner}/{repo}/git/refs/heads/b";

/// A clone `repo` of a bare `origin` where branch `b` (one commit, pushed) was squash-merged into `main` on origin;
/// the clone's own `main` is one commit behind, with `main` checked out. Returns the clone and `b`'s tip.
fn merged(name: &str) -> (PathBuf, String) {
    fake_gh_on_path();
    let root = std::env::temp_dir().join(format!("harness-clean-up-test-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let origin = root.join("origin.git");
    std::fs::create_dir_all(&origin).unwrap();
    git(&origin, &["init", "-q", "--bare"]);
    git(&root, &["clone", "-q", origin.to_str().unwrap(), "repo"]);
    let dir = root.join("repo");
    git(&dir, &["checkout", "-q", "-b", "main"]);
    commit(&dir, "a.txt", "a\n");
    git(&dir, &["push", "-q", "-u", "origin", "main"]);
    git(&dir, &["remote", "set-head", "origin", "main"]);
    git(&dir, &["checkout", "-q", "-b", "b"]);
    let head = commit(&dir, "b.txt", "b\n");
    git(&dir, &["push", "-q", "origin", "b"]);
    git(&dir, &["checkout", "-q", "main"]);
    git(&dir, &["merge", "-q", "--squash", "b"]);
    git(&dir, &["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qm", "squash b"]);
    git(&dir, &["push", "-q", "origin", "main"]);
    git(&dir, &["reset", "-q", "--hard", "HEAD~1"]);
    (dir, head)
}

fn has_branch(dir: &Path, branch: &str) -> bool {
    Command::new("git").args(["rev-parse", "--verify", "--quiet", &format!("refs/heads/{branch}")]).current_dir(dir).output().unwrap().status.success()
}

fn up_to_date(dir: &Path) -> bool {
    git(dir, &["rev-parse", "main"]) == git(dir, &["rev-parse", "origin/main"])
}

fn line(kind: &'static str, text: &str, old: Option<u32>, new: Option<u32>) -> super::DiffLine {
    super::DiffLine { kind, text: text.into(), old, new }
}

/// A repository with branch `b` off `main` that changes `b.txt`, then a commit on `main` after it that changes `m.txt`.
fn branch_repo(name: &str) -> PathBuf {
    let dir = repo(name);
    git(&dir, &["checkout", "-qb", "b"]);
    commit(&dir, "b.txt", "b\n");
    git(&dir, &["checkout", "-q", "main"]);
    commit(&dir, "m.txt", "m\n");
    dir
}

#[test]
fn free_space_is_what_df_reports_free_to_a_user_and_none_for_a_path_it_cannot_read() {
    let dir = std::env::temp_dir();
    // POSIX output, on macOS too: the second line's fourth column is the 1024-byte blocks available.
    let out = Command::new("df").args(["-P", "-k"]).arg(&dir).output().unwrap();
    let table = String::from_utf8(out.stdout).unwrap();
    let df: u64 = table.lines().nth(1).unwrap().split_whitespace().nth(3).unwrap().parse::<u64>().unwrap() * 1024;
    let free = free_space(&dir).unwrap();
    // Other processes write in between, so within a gigabyte.
    assert!(free.abs_diff(df) < 1_000_000_000, "free_space {free}, df {df}");
    assert_eq!(free_space(Path::new("/no/such/folder")), None);
    assert_eq!(free_space(Path::new("nul\0in it")), None);
}
