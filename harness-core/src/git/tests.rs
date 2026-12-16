use super::{
    adds_nothing, awaiting_review, branch_changes, leave_out_merged, note_merged, pull_requests_with_merged, pull_requests_within, slot, branch_file_diff, choose_base, name_status, percent_encode, pull_request_file_image, pull_request_text, reference_ok, repo_path_ok, clean_pools, edit_distance, merged_into_open, origin_is, origin_owner_name, rank_repos, pop_stash, release_slot, remove_worktree, rename_slot, same_slot, repo_name, runs, sort_open, sweep_pools, sweep_repo, take_slot, Checkout, Need, Take, LOW_DISK,
};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

#[test]
fn merged_into_open_keeps_those_into_an_open_branch() {
    let open = vec![serde_json::json!({ "headRefName": "parent", "baseRefName": "main" })];
    let merged = vec![
        serde_json::json!({ "number": 2, "headRefName": "child", "baseRefName": "parent" }),
        serde_json::json!({ "number": 3, "headRefName": "other", "baseRefName": "main" }),
        serde_json::json!({ "number": 4, "headRefName": "orphan", "baseRefName": "gone" }),
    ];
    let kept: Vec<_> = merged_into_open(&open, merged).iter().map(|p| p["number"].as_u64()).collect();
    assert_eq!(kept, [Some(2)]);
}

#[test]
fn leave_out_merged_drops_the_merged_until_github_stops_listing_them() {
    let mut merged = std::collections::HashSet::from([5, 7]);
    let list = serde_json::json!([{ "number": 5, "state": "OPEN" }, { "number": 6, "state": "OPEN" }, { "number": 7, "state": "MERGED" }]);
    let kept = leave_out_merged(&mut merged, list);
    assert_eq!(kept, serde_json::json!([{ "number": 6, "state": "OPEN" }, { "number": 7, "state": "MERGED" }]));
    // GitHub still lists 5 as open, so it stays recorded; 7 has no open entry, so it is done.
    assert_eq!(merged, std::collections::HashSet::from([5]));
    let kept = leave_out_merged(&mut merged, serde_json::json!([{ "number": 6, "state": "OPEN" }]));
    assert_eq!(kept, serde_json::json!([{ "number": 6, "state": "OPEN" }]));
    assert!(merged.is_empty());
}

#[test]
fn leave_out_merged_passes_an_answer_that_is_not_a_list() {
    let mut merged = std::collections::HashSet::from([5]);
    assert_eq!(leave_out_merged(&mut merged, Value::Null), Value::Null);
    assert_eq!(merged, std::collections::HashSet::from([5]));
}

#[test]
fn a_merge_drops_the_pull_request_from_the_cached_list() {
    let dir = repo("merged-here");
    let open = serde_json::json!([{ "number": 1, "state": "OPEN" }, { "number": 2, "state": "OPEN" }]);
    *slot(&dir, "prs").lock().unwrap() = Some((std::time::Instant::now(), Ok(open.clone())));
    assert_eq!(pull_requests_with_merged(&dir).unwrap(), open);
    note_merged(&dir, 1);
    let left = serde_json::json!([{ "number": 2, "state": "OPEN" }]);
    assert_eq!(pull_requests_with_merged(&dir).unwrap(), left);
    assert_eq!(pull_requests_within(&dir, Duration::from_secs(300)).unwrap(), left);
    // Once GitHub's answer leaves it out too, the record goes: a pull request reopened under that number shows again.
    *slot(&dir, "prs").lock().unwrap() = Some((std::time::Instant::now(), Ok(left.clone())));
    assert_eq!(pull_requests_with_merged(&dir).unwrap(), left);
    *slot(&dir, "prs").lock().unwrap() = Some((std::time::Instant::now(), Ok(open.clone())));
    assert_eq!(pull_requests_with_merged(&dir).unwrap(), open);
}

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

#[test]
fn origin_owner_name_reads_the_remote() {
    let dir = repo("origin-owner-name");
    assert_eq!(origin_owner_name(&dir), None);
    git(&dir, &["remote", "add", "origin", "git@github.com:Acme/widgets.git"]);
    assert_eq!(origin_owner_name(&dir).as_deref(), Some("Acme/widgets"));
    assert!(origin_is(&dir, "acme/WIDGETS"));
    assert_eq!(origin_owner_name(&dir.join("..")), None);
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

#[test]
fn sweep_removes_a_merged_clean_old_worktree() {
    let (dir, wt) = sweep_repo_setup("sweep-merged");
    let notes = sweep_after(&dir, DAY, false, false);
    assert!(!wt.exists(), "{notes:?}");
    assert!(!branch_exists(&dir, "b"));
    assert!(notes.iter().any(|n| n.contains("removed")), "{notes:?}");
}

#[test]
fn sweep_keeps_a_worktree_with_a_commit_not_in_main() {
    let (dir, wt) = sweep_repo_setup("sweep-unmerged");
    commit(&wt, "b.txt", "work\n");
    sweep_after(&dir, DAY, false, false);
    assert!(wt.exists() && branch_exists(&dir, "b"));
}

#[test]
fn sweep_keeps_a_worktree_with_another_untracked_file() {
    let (dir, wt) = sweep_repo_setup("sweep-untracked");
    std::fs::write(wt.join("notes.txt"), "mine").unwrap();
    sweep_after(&dir, DAY, false, false);
    assert!(wt.join("notes.txt").exists() && branch_exists(&dir, "b"));
}

#[test]
fn sweep_keeps_a_worktree_changed_in_the_last_day() {
    let (dir, wt) = sweep_repo_setup("sweep-recent");
    sweep_after(&dir, Duration::ZERO, false, false);
    assert!(wt.exists() && branch_exists(&dir, "b"));
}

#[test]
fn sweep_keeps_a_worktree_in_use_or_with_an_open_pull_request() {
    let (dir, wt) = sweep_repo_setup("sweep-in-use");
    sweep_after(&dir, DAY, true, false);
    assert!(wt.exists());
    sweep_after(&dir, DAY, false, true);
    assert!(wt.exists() && branch_exists(&dir, "b"));
    // An error from either check keeps it too.
    sweep_repo(&dir, &[], SystemTime::now() + DAY, &|_| Err("lsof failed".into()), &|_| Ok(false));
    sweep_repo(&dir, &[], SystemTime::now() + DAY, &|_| Ok(false), &|_| Err("gh failed".into()));
    assert!(wt.exists());
}

#[test]
fn sweep_keeps_a_worktree_that_is_a_project_folder() {
    let (dir, wt) = sweep_repo_setup("sweep-project-folder");
    sweep_repo(&dir, &[wt.clone()], SystemTime::now() + DAY, &|_| Ok(false), &|_| Ok(false));
    assert!(wt.exists());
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
        Take::Wait(why) => panic!("waits: {why}"),
    }
}

/// Holds every slot taken through it, as the queue does.
struct Holds(std::cell::RefCell<Vec<PathBuf>>);
impl Holds {
    fn held(&self, p: &Path) -> Option<String> {
        self.0.borrow().contains(&super::real(p)).then(|| format!("#{}", p.display()))
    }
    fn take(&self, dir: &Path, root: &Path, branch: &str, need: Need) -> Take {
        take_slot(dir, root, Checkout::Branch(branch), need, &|p| self.held(p), &|p| Ok(self.0.borrow_mut().push(super::real(p)))).unwrap()
    }
}

#[test]
fn on_branch_needs_the_branch_checked_out_and_nothing_uncommitted() {
    let (dir, root) = slot_setup("on-branch");
    let slot = take(&dir, &root, Checkout::Branch("one"), NONE_HELD);
    assert!(super::on_branch(&slot, "one"));
    assert!(!super::on_branch(&slot, "two"));
    std::fs::write(slot.join("loose.txt"), "x").unwrap();
    assert!(!super::on_branch(&slot, "one"));
    assert!(!super::on_branch(&root.join("gone"), "one"));
}

#[test]
fn main_checkout_of_a_slot_is_its_repository() {
    let (dir, root) = slot_setup("main-checkout");
    let slot = take(&dir, &root, Checkout::Branch("one"), NONE_HELD);
    assert_eq!(super::main_checkout(&slot).map(|p| super::real(Path::new(&p))), Some(super::real(&dir)));
    assert_eq!(super::main_checkout(&dir).map(|p| super::real(Path::new(&p))), Some(super::real(&dir)));
    assert_eq!(super::main_checkout(&root.join("gone")), None);
}

#[test]
fn a_fifth_take_waits_and_names_the_holders() {
    let (dir, root) = slot_setup("slot-fifth");
    let holds = Holds(Default::default());
    for n in 1..=4 {
        assert!(matches!(holds.take(&dir, &root, &format!("b{n}"), PLAIN), Take::Got(p) if p.ends_with(format!("wt-{n}"))));
    }
    let Take::Wait(why) = holds.take(&dir, &root, "b5", PLAIN) else { panic!("a fifth slot") };
    assert!(why.starts_with("all 4 are in use") && why.contains("wt-4"), "{why}");
    assert!(!root.join("wt-5").exists());
    // Once one is given back, the next take gets it, with the branch it had kept.
    holds.0.borrow_mut().remove(1);
    let two = super::real(&root.join("wt-2"));
    assert_eq!(release_slot(&root, 4, &two, false), Ok(()));
    assert!(matches!(holds.take(&dir, &root, "b5", PLAIN), Take::Got(p) if super::real(&p) == two));
    assert!(branch_exists(&dir, "b2"));
}

#[test]
fn a_pool_keeps_the_size_it_is_given() {
    let (dir, root) = slot_setup("slot-size");
    let holds = Holds(Default::default());
    let six = Need { size: 6, ..PLAIN };
    for n in 1..=6 {
        assert!(matches!(holds.take(&dir, &root, &format!("b{n}"), six), Take::Got(p) if p.ends_with(format!("wt-{n}"))));
    }
    let Take::Wait(why) = holds.take(&dir, &root, "b7", six) else { panic!("a seventh slot") };
    assert!(why.starts_with("all 6 are in use"), "{why}");
    // Once the pool is made smaller, a slot above its size goes when given back, and a free one when swept.
    holds.0.borrow_mut().clear();
    let (three, five) = (root.join("wt-3"), root.join("wt-5"));
    assert_eq!(release_slot(&root, 2, &three, false), Ok(()));
    assert!(!three.exists());
    assert!(sweep_pools(&root, 2, NONE_HELD).is_empty());
    assert!(!five.exists() && root.join("wt-2").exists());
}

#[test]
fn do_it_now_grows_above_four_only_with_ten_gb_free() {
    let (dir, root) = slot_setup("slot-grow");
    let holds = Holds(Default::default());
    for n in 1..=4 {
        holds.take(&dir, &root, &format!("b{n}"), PLAIN);
    }
    let low = Need { size: 4, grow: true, disk: false, free: Some(9_000_000_000), agent: None };
    let Take::Wait(why) = holds.take(&dir, &root, "now", low) else { panic!("grew on a full disk") };
    assert!(why.starts_with("the disk is too full"), "{why}");
    let room = Need { size: 4, grow: true, disk: false, free: Some(LOW_DISK), agent: None };
    let Take::Got(five) = holds.take(&dir, &root, "now", room) else { panic!("did not grow") };
    assert!(five.ends_with("wt-5"));
    // Given back, a slot above four goes; its branch stays.
    assert_eq!(release_slot(&root, 4, &five, false), Ok(()));
    assert!(!five.exists() && branch_exists(&dir, "now"));
    // A conversation waits on a full disk even with slots free.
    let talk = Need { size: 4, grow: false, disk: true, free: Some(1), agent: None };
    assert!(matches!(holds.take(&dir, &root, "talk", talk), Take::Wait(w) if w.starts_with("the disk is too full")));
}

#[test]
fn another_repositorys_free_slot_is_made_again_for_this_one() {
    let (one, root) = slot_setup("slot-other-a");
    let (two, _) = sweep_repo_setup("slot-other-b");
    let holds = Holds(Default::default());
    for n in 1..=4 {
        holds.take(&one, &root, &format!("a{n}"), PLAIN);
    }
    let slot = take(&two, &root, Checkout::Branch("fresh"), NONE_HELD);
    assert!(slot.ends_with("wt-1"), "{slot:?}");
    assert_eq!(super::main_checkout(&slot).map(|p| super::real(Path::new(&p))), Some(super::real(&two)));
    assert_eq!(git(&slot, &["branch", "--show-current"]), "fresh");
    assert!(branch_exists(&one, "a1"));
    assert!(!git(&one, &["worktree", "list"]).contains("wt-1"));
}

#[test]
fn a_slot_is_named_wt_n_or_wt_n_and_its_agent() {
    for name in ["wt-2", "wtc-1", "agent-3", "wt-2-plucky-otter", "wtc-10-odd-yak2"] {
        assert!(super::is_slot(Path::new(name)), "{name}");
    }
    for name in ["wt-", "wt-x", "wt-2-", "wtc", "slots", "wt--odd-yak", "wt-2x-odd-yak"] {
        assert!(!super::is_slot(Path::new(name)), "{name}");
    }
    assert_eq!(super::slot_number(Path::new("/p/wtc-10-odd-yak2")), Some(10));
    assert!(same_slot(Path::new("/p/wt-2"), Path::new("/p/wt-2-odd-yak")));
    assert!(!same_slot(Path::new("/p/wt-2"), Path::new("/q/wt-2")));
    assert!(!same_slot(Path::new("/p/wt-2"), Path::new("/p/wt-3")));
    assert!(!same_slot(Path::new("/p/a"), Path::new("/p/a")));
    // Renamed for another agent, it changed hands.
    assert!(same_slot(Path::new("/p/wt-2-odd-yak"), Path::new("/p/wt-2-odd-yak")));
    assert!(!same_slot(Path::new("/p/wt-2-odd-yak"), Path::new("/p/wt-2-calm-lynx")));
}

#[test]
fn a_slot_takes_its_new_holders_name_and_keeps_it_while_in_use() {
    let (dir, root) = slot_setup("slot-names");
    let holds = Holds(Default::default());
    let yak = Need { agent: Some("odd-yak"), ..PLAIN };
    let Take::Got(first) = holds.take(&dir, &root, "one", yak) else { panic!("no slot") };
    assert!(first.ends_with("wt-1-odd-yak"), "{first:?}");
    // A new slot takes the lowest number no slot has, whatever its name.
    let Take::Got(second) = holds.take(&dir, &root, "two", Need { agent: Some("calm-lynx"), ..PLAIN }) else { panic!("no slot") };
    assert!(second.ends_with("wt-2-calm-lynx"), "{second:?}");
    // Given back, the slot goes to the next agent under that agent's name, moved by git with its branch kept.
    holds.0.borrow_mut().clear();
    let Take::Got(moved) = holds.take(&dir, &root, "one", Need { agent: Some("plucky-otter"), ..PLAIN }) else { panic!("no slot") };
    assert!(moved.ends_with("wt-1-plucky-otter"), "{moved:?}");
    assert!(!first.exists());
    assert_eq!(git(&moved, &["branch", "--show-current"]), "one");
    assert!(git(&dir, &["worktree", "list"]).contains("wt-1-plucky-otter"));
    // Taken again by the same agent it keeps its name; with no agent it goes back to its number alone.
    assert_eq!(rename_slot(&moved, Some("plucky-otter"), true), Ok(moved.clone()));
    let refused = rename_slot(&moved, Some("odd-yak"), true).unwrap_err();
    assert!(refused.contains("keeps its name"), "{refused}");
    assert!(moved.exists());
    let plain = rename_slot(&moved, None, false).unwrap();
    assert!(plain.ends_with("wt-1") && plain.exists() && !moved.exists());
    assert!(rename_slot(&root, None, false).unwrap_err().contains("not a working tree of a pool"));
    let gone = rename_slot(&root.join("wt-9"), Some("odd-yak"), false).unwrap_err();
    assert!(gone.contains("is gone"), "{gone}");
}

#[test]
fn another_repositorys_free_slot_comes_back_under_the_new_holders_name() {
    let (one, root) = slot_setup("slot-names-a");
    let (two, _) = sweep_repo_setup("slot-names-b");
    let holds = Holds(Default::default());
    for n in 1..=4 {
        holds.take(&one, &root, &format!("a{n}"), PLAIN);
    }
    let held = |p: &Path| (!p.ends_with("wt-3")).then(|| "busy".to_string());
    let Take::Got(slot) = take_slot(&two, &root, Checkout::Branch("fresh"), Need { agent: Some("odd-yak"), ..PLAIN }, &held, &|_| Ok(())).unwrap() else { panic!("no slot") };
    assert!(slot.ends_with("wt-3-odd-yak"), "{slot:?}");
    assert!(!root.join("wt-3").exists());
    assert_eq!(super::main_checkout(&slot).map(|p| super::real(Path::new(&p))), Some(super::real(&two)));
}

#[test]
fn a_detached_head_with_commits_on_no_branch_is_not_free() {
    let (dir, root) = slot_setup("slot-detached-work");
    let slot = take(&dir, &root, Checkout::Branch("one"), NONE_HELD);
    git(&slot, &["checkout", "-q", "--detach"]);
    commit(&slot, "lost.txt", "x\n");
    let next = take(&dir, &root, Checkout::Branch("two"), NONE_HELD);
    assert!(next.ends_with("wt-2"), "{next:?}");
    assert!(slot.join("lost.txt").exists());
    assert_eq!(release_slot(&root, 4, &slot, false), Err("its commits are on no branch".into()));
    // Detached on a branch's commit, it is free.
    git(&slot, &["checkout", "-q", "--detach", "one"]);
    assert_eq!(super::real(&take(&dir, &root, Checkout::Branch("three"), NONE_HELD)), super::real(&slot));
}

#[test]
fn take_slot_checks_out_a_local_branch_at_its_own_commit() {
    let (dir, root) = slot_setup("slot-local-branch");
    git(&dir, &["branch", "kept"]);
    let first = take(&dir, &root, Checkout::Branch("kept"), NONE_HELD);
    commit(&first, "kept.txt", "x\n");
    let tip = git(&first, &["rev-parse", "HEAD"]);
    git(&first, &["checkout", "-q", "--detach", "origin/main"]);
    let slot = take(&dir, &root, Checkout::Branch("kept"), NONE_HELD);
    assert_eq!(super::real(&slot), super::real(&first));
    assert_eq!(git(&slot, &["branch", "--show-current"]), "kept");
    assert_eq!(git(&slot, &["rev-parse", "HEAD"]), tip);
}

#[test]
fn a_branch_left_in_a_free_slot_of_another_pool_moves_to_the_new_slot() {
    let (dir, root) = slot_setup("slot-branch-elsewhere-free");
    let other_pool = dir.parent().unwrap().join("conversation-worktrees");
    let left = take_slot(&dir, &other_pool, Checkout::Branch("kept"), PLAIN, NONE_HELD, &|_| Ok(())).unwrap();
    let Take::Got(left) = left else { panic!("no slot") };
    let slot = take(&dir, &root, Checkout::Branch("kept"), NONE_HELD);
    assert_eq!(git(&slot, &["branch", "--show-current"]), "kept");
    assert_eq!(git(&left, &["branch", "--show-current"]), "", "detached where it was left");
}

#[test]
fn a_branch_open_in_a_held_slot_is_refused_naming_the_holder() {
    let (dir, root) = slot_setup("slot-branch-elsewhere-held");
    let first = take(&dir, &root, Checkout::Branch("kept"), NONE_HELD);
    let held = |p: &Path| (super::real(p) == super::real(&first)).then(|| "T6 calm-lynx".to_string());
    let refused = take_slot(&dir, &root, Checkout::Branch("kept"), PLAIN, &held, &|_| Ok(())).unwrap_err();
    assert_eq!(refused, "Branch kept is open in wt-1, kept there by T6 calm-lynx.");
    assert_eq!(git(&first, &["branch", "--show-current"]), "kept");
}

#[test]
fn a_branch_checked_out_outside_a_pool_is_refused() {
    let (dir, root) = slot_setup("slot-branch-elsewhere-main");
    git(&dir, &["checkout", "-q", "-b", "kept"]);
    let refused = take_slot(&dir, &root, Checkout::Branch("kept"), PLAIN, NONE_HELD, &|_| Ok(())).unwrap_err();
    assert!(refused.starts_with("Branch kept is checked out in ") && refused.ends_with("; switch that folder to another branch first."), "{refused}");
}

#[test]
fn take_slot_checks_out_a_pull_request_branch_detached() {
    let (dir, root) = slot_setup("slot-detached");
    git(&dir, &["update-ref", "refs/remotes/origin/pr", "main"]);
    let slot = take(&dir, &root, Checkout::Detached("pr"), NONE_HELD);
    assert_eq!(git(&slot, &["branch", "--show-current"]), "");
    assert!(!branch_exists(&dir, "pr"));
}

#[test]
fn release_stashes_uncommitted_files_and_keeps_build_folders() {
    let (dir, root) = slot_setup("slot-dirty");
    commit(&dir, ".gitignore", "target\n");
    git(&dir, &["update-ref", "refs/remotes/origin/main", "main"]);
    let slot = take(&dir, &root, Checkout::Branch("left"), NONE_HELD);
    std::fs::write(slot.join("a.txt"), "changed\n").unwrap();
    std::fs::write(slot.join("new.txt"), "new\n").unwrap();
    std::fs::create_dir_all(slot.join("target")).unwrap();
    std::fs::write(slot.join("target/build"), "x").unwrap();
    assert!(release_slot(&root, 4, &slot, true).is_err(), "a program runs in it");
    assert_eq!(release_slot(&root, 4, &slot, false), Ok(()));
    assert_eq!(git(&slot, &["status", "--porcelain"]), "");
    assert!(slot.join("target/build").exists(), "ignored files stay");
    assert!(git(&dir, &["stash", "list"]).contains("on branch left"));
    assert_eq!(super::real(&take(&dir, &root, Checkout::Branch("next"), NONE_HELD)), super::real(&slot));
    assert!(slot.join("target/build").exists());
    // Cleaning the free slots for disk space takes the build folders.
    clean_pools(std::slice::from_ref(&root), NONE_HELD);
    assert!(!slot.join("target").exists());
}

#[test]
fn a_taken_rust_slot_builds_into_its_cache_which_cleaning_the_free_slots_removes() {
    let (dir, root) = slot_setup("slot-cache");
    commit(&dir, ".gitignore", "/target\n");
    commit(&dir, "Cargo.toml", "[workspace]\n");
    git(&dir, &["update-ref", "refs/remotes/origin/main", "main"]);
    let slot = take(&dir, &root, Checkout::Branch("cached"), NONE_HELD);
    let cache = super::caches::slot_cache(&root, &slot, &super::real(&dir)).unwrap().join("cargo-target");
    assert_eq!(std::fs::read_link(slot.join("target")).unwrap(), cache);
    std::fs::write(cache.join("build"), "x").unwrap();
    // Held, its cache stays.
    clean_pools(std::slice::from_ref(&root), &|_| Some("T1".into()));
    assert!(cache.join("build").exists());
    clean_pools(std::slice::from_ref(&root), NONE_HELD);
    assert!(!slot.join("target").exists());
    assert!(!cache.exists());
}

#[test]
fn files_stashed_when_a_tree_was_taken_come_back_in_the_next_one() {
    let (dir, root) = slot_setup("slot-pop");
    let holds = Holds(Default::default());
    let Take::Got(first) = holds.take(&dir, &root, "mine", Need { agent: Some("odd-yak"), ..PLAIN }) else { panic!("no slot") };
    std::fs::write(first.join("a.txt"), "mine\n").unwrap();
    let mark = format!("harness: left in {} on ", first.display());
    assert_eq!(release_slot(&root, 4, &first, false), Ok(()));
    holds.0.borrow_mut().clear();
    // Another item takes it meanwhile, so the next tree is another slot.
    let Take::Got(other) = holds.take(&dir, &root, "theirs", Need { agent: Some("calm-lynx"), ..PLAIN }) else { panic!("no slot") };
    assert!(other.ends_with("wt-1-calm-lynx"), "{other:?}");
    // A stash made since moves the found one's number.
    std::fs::write(dir.join("a.txt"), "someone else's\n").unwrap();
    git(&dir, &["stash", "push", "-q", "-m", "someone else's"]);
    let Take::Got(next) = holds.take(&dir, &root, "mine", Need { agent: Some("odd-yak"), ..PLAIN }) else { panic!("no slot") };
    assert!(next.ends_with("wt-2-odd-yak"), "{next:?}");
    assert_eq!(pop_stash(&next, &mark), Ok(true));
    assert_eq!(std::fs::read_to_string(next.join("a.txt")).unwrap(), "mine\n");
    let left = git(&dir, &["stash", "list"]);
    assert!(!left.contains(&mark) && left.contains("someone else's"), "{left}");
    assert_eq!(pop_stash(&next, &mark), Ok(false));
    // A stash that does not apply stays.
    git(&next, &["commit", "-qam", "mine"]);
    std::fs::write(next.join("a.txt"), "again\n").unwrap();
    git(&next, &["stash", "push", "-q", "-m", &format!("{mark}branch mine")]);
    std::fs::write(next.join("a.txt"), "clash\n").unwrap();
    assert!(pop_stash(&next, &mark).is_err());
    assert!(git(&dir, &["stash", "list"]).contains(&mark));
}

#[test]
fn sweep_pools_removes_old_per_repository_slots_that_are_free() {
    let (dir, root) = slot_setup("slot-sweep");
    let old = root.join("repo");
    let holds = Holds(Default::default());
    let (Take::Got(free), Take::Got(held)) = (holds.take(&dir, &old, "f", PLAIN), holds.take(&dir, &old, "h", PLAIN)) else { panic!("waits") };
    let held_real = super::real(&held);
    let notes = sweep_pools(&root, 4, &|p| (super::real(p) == held_real).then(|| "#1".into()));
    assert!(notes.is_empty(), "{notes:?}");
    assert!(!free.exists() && held.exists() && branch_exists(&dir, "f"));
}

#[test]
fn sweep_skips_a_slot() {
    let (dir, root) = slot_setup("sweep-slot");
    let slot = take(&dir, &root, Checkout::Branch("s"), NONE_HELD);
    let notes = sweep_after(&dir, DAY, false, false);
    assert!(slot.exists() && branch_exists(&dir, "s"), "{notes:?}");
    assert!(!notes.iter().any(|n| n.contains("wt-1")), "{notes:?}");
}

#[test]
fn worktree_with_only_ds_store_is_removed() {
    let dir = repo("ds-only");
    let wt = worktree_with_ds_store(&dir);
    assert_eq!(remove_worktree(&dir, wt.to_str().unwrap()), Ok(()));
    assert!(!wt.exists());
}

#[test]
fn worktree_with_other_untracked_file_is_kept() {
    let dir = repo("ds-and-other");
    let wt = worktree_with_ds_store(&dir);
    std::fs::write(wt.join("notes.txt"), "mine").unwrap();
    assert!(remove_worktree(&dir, wt.to_str().unwrap()).is_err());
    assert!(wt.join("notes.txt").exists() && wt.join(".DS_Store").exists());
}

#[test]
fn deregistered_leftover_folder_is_removed() {
    let dir = repo("leftover");
    let wt = worktree_with_ds_store(&dir);
    std::fs::remove_file(wt.join(".DS_Store")).unwrap();
    std::fs::remove_file(wt.join("sub/.DS_Store")).unwrap();
    // As after git deregistered it and failed to delete the folder: a plain folder of committed files.
    git(&dir, &["worktree", "remove", wt.to_str().unwrap()]);
    std::fs::create_dir_all(wt.join("sub")).unwrap();
    std::fs::write(wt.join("sub/a.txt"), "a").unwrap();
    assert_eq!(remove_worktree(&dir, wt.to_str().unwrap()), Ok(()));
    assert!(!wt.exists());
}

#[test]
fn branch_whose_extra_commit_is_an_empty_merge_adds_nothing() {
    let dir = repo("empty-merge");
    git(&dir, &["checkout", "-qb", "b"]);
    commit(&dir, "b.txt", "b\n");
    // The pull request is squash-merged into main, then main moves on and is merged into the branch.
    git(&dir, &["checkout", "-q", "main"]);
    git(&dir, &["merge", "-q", "--squash", "b"]);
    git(&dir, &["commit", "-qm", "squash"]);
    commit(&dir, "c.txt", "c\n");
    git(&dir, &["checkout", "-q", "b"]);
    git(&dir, &["merge", "-q", "--no-edit", "main"]);
    assert!(adds_nothing(&dir, "main", "b"));
    commit(&dir, "d.txt", "new work\n");
    assert!(!adds_nothing(&dir, "main", "b"));
}

#[test]
fn sorts_open_pull_requests_after_a_merge() {
    let pr = |n: u32, base: &str, mergeable: &str, mine: bool| serde_json::json!({ "number": n, "baseRefName": base, "mergeable": mergeable, "mine": mine });
    let prs = [
        pr(1, "main", "MERGEABLE", true),
        pr(2, "main", "CONFLICTING", true),
        pr(3, "other", "MERGEABLE", true),
        pr(4, "main", "UNKNOWN", true),
        pr(5, "main", "MERGEABLE", false),
    ];
    let (update, conflicting, unknown) = sort_open(&prs, "main");
    let numbers = |v: Vec<&Value>| v.iter().map(|p| p["number"].as_u64().unwrap()).collect::<Vec<_>>();
    assert_eq!(numbers(update), [1]);
    assert_eq!(numbers(conflicting), [2]);
    assert_eq!(numbers(unknown), [4]);
}

#[test]
fn repo_names() {
    assert_eq!(repo_name("acme/widgets"), Ok("widgets"));
    assert_eq!(repo_name("https://github.com/acme/widgets.git"), Ok("widgets"));
    assert_eq!(repo_name("https://github.com/acme/widgets/"), Ok("widgets"));
    assert_eq!(repo_name("git@github.com:acme/widgets.git"), Ok("widgets"));
    assert_eq!(repo_name("ssh://git@github.com/acme/widgets"), Ok("widgets"));
    for bad in ["", "widgets", "-acme/widgets", "acme/../x", "acme/a b", "a/b/c", "file:///x", "ext::sh", "https://x/..", "acme/.."] {
        assert!(repo_name(bad).is_err(), "{bad}");
    }
}

#[test]
fn runs_give_each_check_its_state_and_step() {
    let rollup: Vec<Value> = serde_json::from_str(
        r#"[
            {"__typename": "CheckRun", "name": "build", "status": "IN_PROGRESS", "detailsUrl": "https://github.com/o/r/actions/runs/1/job/42"},
            {"__typename": "CheckRun", "name": "lint", "status": "COMPLETED", "conclusion": "SUCCESS", "detailsUrl": "https://github.com/o/r/actions/runs/1/job/43"},
            {"__typename": "CheckRun", "name": "test", "status": "COMPLETED", "conclusion": "FAILURE", "detailsUrl": "https://github.com/o/r/actions/runs/1/job/44"},
            {"__typename": "StatusContext", "context": "ci/legacy", "state": "PENDING", "targetUrl": "https://ci.example/1"},
            {"__typename": "CheckRun", "name": "deploy", "status": "QUEUED", "detailsUrl": "https://github.com/o/r/actions/runs/1/job/45"},
            {"__typename": "CheckRun", "name": "docs", "status": "COMPLETED", "conclusion": "SKIPPED"},
            {"__typename": "CheckRun", "name": "e2e", "status": "COMPLETED", "conclusion": "CANCELLED"},
            {"__typename": "StatusContext", "context": "ci/old", "state": "ERROR"}
        ]"#,
    )
    .unwrap();
    let asked = std::cell::RefCell::new(Vec::new());
    let got = runs(&rollup, |job| {
        asked.borrow_mut().push(job.to_string());
        (job == "42").then(|| "Run tests".to_string())
    });
    let want = serde_json::json!([
        {"name": "build", "state": "running", "result": "running", "step": "Run tests", "startedAt": null, "completedAt": null},
        {"name": "lint", "state": "passed", "result": "passed", "step": "lint", "startedAt": null, "completedAt": null},
        {"name": "test", "state": "failed", "result": "failed", "step": "test", "startedAt": null, "completedAt": null},
        {"name": "ci/legacy", "state": "running", "result": "running", "step": "ci/legacy", "startedAt": null, "completedAt": null},
        {"name": "deploy", "state": "running", "result": "running", "step": "deploy", "startedAt": null, "completedAt": null},
        {"name": "docs", "state": "passed", "result": "skipped", "step": "docs", "startedAt": null, "completedAt": null},
        {"name": "e2e", "state": "failed", "result": "cancelled", "step": "e2e", "startedAt": null, "completedAt": null},
        {"name": "ci/old", "state": "failed", "result": "failed", "step": "ci/old", "startedAt": null, "completedAt": null},
    ]);
    assert_eq!(got, want);
    // Only running jobs are looked up; a finished one or a commit status costs no call.
    assert_eq!(*asked.borrow(), ["42", "45"]);
}

// `clean_up` pinned from outside: real repositories with a bare `origin`, and a fake `gh` on PATH that answers from
// `.git/gh-ref` (the branch's tip on GitHub) and `.git/gh-delete` (its deletion), shell lines each, and logs every call.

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

#[test]
fn clean_up_refuses_an_unknown_or_default_branch() {
    let (dir, head) = merged("refuses");
    let note = ["The branch was not cleaned up: its name or the default branch's is unknown."];
    for (branch, default) in [("", "main"), ("b", ""), ("main", "main")] {
        assert_eq!(super::clean_up(&dir, branch, default, default, &head, false), note, "{branch:?} {default:?}");
    }
    assert!(has_branch(&dir, "b"));
    assert!(gh_calls(&dir).is_empty());
    assert!(!up_to_date(&dir));
}

#[test]
fn clean_up_from_the_default_branch_updates_it_and_deletes_both_branches() {
    let (dir, head) = merged("from-default");
    gh_answers(&dir, &format!("echo {head}"), "true");
    assert_eq!(super::clean_up(&dir, "b", "main", "main", &head, false), Vec::<String>::new());
    assert!(up_to_date(&dir));
    assert!(!has_branch(&dir, "b"));
    assert_eq!(git(&dir, &["branch", "--show-current"]), "main");
    assert_eq!(gh_calls(&dir), [GH_REF, GH_DELETE]);
}

#[test]
fn clean_up_on_the_merged_branch_switches_to_the_default_branch() {
    let (dir, head) = merged("on-branch");
    git(&dir, &["checkout", "-q", "b"]);
    gh_answers(&dir, &format!("echo {}", head.to_uppercase()), "true");
    assert_eq!(super::clean_up(&dir, "b", "main", "main", &head.to_uppercase(), false), Vec::<String>::new());
    assert_eq!(git(&dir, &["branch", "--show-current"]), "main");
    assert!(up_to_date(&dir));
    assert!(!has_branch(&dir, "b"));
}

#[test]
fn clean_up_keeps_the_merged_branch_checked_out_with_changes() {
    let (dir, head) = merged("on-branch-dirty");
    git(&dir, &["checkout", "-q", "b"]);
    std::fs::write(dir.join("b.txt"), "changed\n").unwrap();
    gh_answers(&dir, &format!("echo {head}"), "true");
    assert_eq!(super::clean_up(&dir, "b", "main", "main", &head, false), ["The local branch `b` was kept: it is still checked out in this folder."]);
    assert_eq!(git(&dir, &["branch", "--show-current"]), "b");
    assert!(up_to_date(&dir), "main is fetched into place while b is checked out");
    assert_eq!(gh_calls(&dir), [GH_REF, GH_DELETE]);
}

#[test]
fn clean_up_notes_a_default_branch_that_cannot_fast_forward() {
    let (dir, head) = merged("diverged-current");
    commit(&dir, "local.txt", "local\n");
    gh_answers(&dir, &format!("echo {head}"), "true");
    let notes = super::clean_up(&dir, "b", "main", "main", &head, false);
    assert!(notes.len() == 1 && notes[0].starts_with("The local `main` was not updated (it may have diverged from GitHub's or be checked out elsewhere): "), "{notes:?}");
    assert!(!has_branch(&dir, "b"));

    let (dir, head) = merged("diverged-other");
    commit(&dir, "local.txt", "local\n");
    git(&dir, &["checkout", "-q", "--detach"]);
    gh_answers(&dir, &format!("echo {head}"), "true");
    let notes = super::clean_up(&dir, "b", "main", "main", &head, false);
    assert!(notes.len() == 1 && notes[0].starts_with("The local `main` was not updated (it may have diverged from GitHub's or be checked out elsewhere): "), "{notes:?}");
    assert!(!has_branch(&dir, "b"));
}

#[test]
fn clean_up_leaves_a_forks_branch_on_github_alone() {
    let (dir, head) = merged("fork");
    assert_eq!(super::clean_up(&dir, "b", "main", "main", &head, true), Vec::<String>::new());
    assert!(gh_calls(&dir).is_empty());
    assert!(!has_branch(&dir, "b"));
}

#[test]
fn clean_up_reports_what_github_says_about_the_branch() {
    let fail = |msg: &str| format!("echo '{msg}' >&2; exit 1");
    let cases = [
        ("not-found", fail("gh: Not Found (HTTP 404)"), "true".to_string(), vec![GH_REF], vec![]),
        ("ref-error", fail("gh: Server Error (HTTP 500)"), "true".to_string(), vec![GH_REF], vec!["The branch `b` was not deleted on GitHub: gh: Server Error (HTTP 500)"]),
        ("gone", "echo HEAD".to_string(), fail("gh: Reference does not exist (HTTP 422)"), vec![GH_REF, GH_DELETE], vec![]),
        ("delete-error", "echo HEAD".to_string(), fail("gh: Forbidden (HTTP 403)"), vec![GH_REF, GH_DELETE], vec!["The branch `b` was not deleted on GitHub: gh: Forbidden (HTTP 403)"]),
    ];
    for (name, tip, delete, calls, notes) in cases {
        let (dir, head) = merged(name);
        gh_answers(&dir, &tip.replace("HEAD", &head), &delete);
        assert_eq!(super::clean_up(&dir, "b", "main", "main", &head, false), notes, "{name}");
        assert_eq!(gh_calls(&dir), calls, "{name}");
        assert!(!has_branch(&dir, "b"), "{name}");
    }
}

#[test]
fn clean_up_keeps_both_branches_when_the_merged_commit_is_unknown() {
    let (dir, head) = merged("no-head");
    gh_answers(&dir, &format!("echo {head}"), "true");
    assert_eq!(
        super::clean_up(&dir, "b", "main", "main", "", false),
        [
            "The branch `b` was kept on GitHub: it has commits pushed after the merge.",
            "The local branch `b` was kept: it has commits that are not in the pull request."
        ]
    );
    assert_eq!(gh_calls(&dir), [GH_REF]);
    assert!(has_branch(&dir, "b"));
}

#[test]
fn clean_up_keeps_branches_with_commits_after_the_merge() {
    let (dir, head) = merged("later-commits");
    git(&dir, &["checkout", "-q", "b"]);
    let later = commit(&dir, "c.txt", "c\n");
    git(&dir, &["checkout", "-q", "main"]);
    gh_answers(&dir, &format!("echo {later}"), "true");
    assert_eq!(
        super::clean_up(&dir, "b", "main", "main", &head, false),
        [
            "The branch `b` was kept on GitHub: it has commits pushed after the merge.",
            "The local branch `b` was kept: it has commits that are not in the pull request."
        ]
    );
    assert_eq!(gh_calls(&dir), [GH_REF]);
    assert!(has_branch(&dir, "b"));
}

#[test]
fn clean_up_counts_a_tip_that_adds_nothing_to_the_default_branch_as_merged() {
    let (dir, head) = merged("adds-nothing");
    git(&dir, &["checkout", "-q", "b"]);
    git(&dir, &["-c", "user.name=t", "-c", "user.email=t@t", "merge", "-q", "--no-edit", "origin/main"]);
    let tip = git(&dir, &["rev-parse", "HEAD"]);
    git(&dir, &["push", "-q", "origin", "b"]);
    git(&dir, &["checkout", "-q", "main"]);
    gh_answers(&dir, &format!("echo {tip}"), "true");
    assert_eq!(super::clean_up(&dir, "b", "main", "main", &head, false), Vec::<String>::new());
    assert_eq!(gh_calls(&dir), [GH_REF, GH_DELETE]);
    assert!(!has_branch(&dir, "b"));
}

#[test]
fn clean_up_counts_a_local_tip_behind_the_merged_commit_as_merged() {
    let (dir, _) = merged("behind");
    // The merged commit is on GitHub only, as after "Update and merge": fetched by its id.
    git(&dir, &["checkout", "-q", "b"]);
    let head = commit(&dir, "later.txt", "later\n");
    git(&dir, &["push", "-q", "origin", "b"]);
    git(&dir, &["checkout", "-q", "main"]);
    git(&dir, &["reset", "-q", "--hard", "HEAD"]);
    git(&dir, &["branch", "-f", "b", "b~1"]);
    git(&dir, &["update-ref", "-d", "refs/remotes/origin/b"]);
    git(&dir, &["reflog", "expire", "--expire=now", "--all"]);
    git(&dir, &["gc", "-q", "--prune=now"]);
    assert!(!Command::new("git").args(["cat-file", "-e", &format!("{head}^{{commit}}")]).current_dir(&dir).output().unwrap().status.success());
    gh_answers(&dir, &format!("echo {head}"), "true");
    assert_eq!(super::clean_up(&dir, "b", "main", "main", &head, false), Vec::<String>::new());
    assert!(!has_branch(&dir, "b"));
}

#[test]
fn clean_up_without_a_local_branch_stops_after_github() {
    let (dir, head) = merged("no-local");
    git(&dir, &["branch", "-D", "b"]);
    gh_answers(&dir, &format!("echo {head}"), "true");
    assert_eq!(super::clean_up(&dir, "b", "main", "main", &head, false), Vec::<String>::new());
    assert_eq!(gh_calls(&dir), [GH_REF, GH_DELETE]);
    assert!(up_to_date(&dir));
}

#[test]
fn clean_up_removes_a_clean_working_tree_on_the_branch_and_keeps_a_dirty_one() {
    let (dir, head) = merged("worktree");
    let wt = dir.parent().unwrap().join("wt");
    git(&dir, &["worktree", "add", "-q", wt.to_str().unwrap(), "b"]);
    gh_answers(&dir, &format!("echo {head}"), "true");
    assert_eq!(super::clean_up(&dir, "b", "main", "main", &head, true), Vec::<String>::new());
    assert!(!wt.exists());
    assert!(!has_branch(&dir, "b"));

    let (dir, head) = merged("worktree-dirty");
    let wt = dir.parent().unwrap().join("wt");
    git(&dir, &["worktree", "add", "-q", wt.to_str().unwrap(), "b"]);
    std::fs::write(wt.join("new.txt"), "new\n").unwrap();
    let path = super::real(&wt).display().to_string();
    let notes = super::clean_up(&dir, "b", "main", "main", &head, true);
    assert!(notes.len() == 1 && notes[0].starts_with(&format!("The working tree at {path} was not removed: ")) && notes[0].ends_with("Its branch `b` was kept."), "{notes:?}");
    assert!(wt.join("new.txt").exists());
    assert!(has_branch(&dir, "b"));
}

#[test]
fn clean_up_clears_a_clean_slot_on_the_branch_and_stashes_a_dirty_ones_files() {
    let (dir, head) = merged("slot");
    let slot = dir.parent().unwrap().join("wt-1");
    git(&dir, &["worktree", "add", "-q", slot.to_str().unwrap(), "b"]);
    assert_eq!(super::clean_up(&dir, "b", "main", "main", &head, true), Vec::<String>::new());
    assert_eq!(git(&slot, &["rev-parse", "HEAD"]), git(&dir, &["rev-parse", "origin/main"]));
    assert_eq!(git(&slot, &["branch", "--show-current"]), "");
    assert!(!has_branch(&dir, "b"));

    let (dir, head) = merged("slot-dirty");
    let slot = dir.parent().unwrap().join("agent-1");
    git(&dir, &["worktree", "add", "-q", slot.to_str().unwrap(), "b"]);
    std::fs::write(slot.join("new.txt"), "new\n").unwrap();
    std::fs::write(slot.join("a.txt"), "changed\n").unwrap();
    assert_eq!(super::clean_up(&dir, "b", "main", "main", &head, true), Vec::<String>::new());
    assert_eq!(git(&slot, &["branch", "--show-current"]), "");
    assert_eq!(git(&slot, &["status", "--porcelain", "--untracked-files=all"]), "");
    assert!(git(&dir, &["stash", "list", "--format=%gs"]).contains(&format!("harness: left in {} on branch b", super::real(&slot).display())));
    assert!(git(&dir, &["show", "--name-only", "--format=", "stash@{0}^3"]).contains("new.txt"));
    assert!(!has_branch(&dir, "b"));
}

#[test]
fn clean_up_frees_the_slot_of_a_branch_merged_into_another_pull_requests_branch() {
    // A deklonk pull request: `b` squash-merged into feature branch `f`, while the worker's slot still has `b` checked
    // out with the untracked files deklonk writes.
    let (dir, head) = merged("deklonk");
    git(&dir, &["push", "-q", "origin", "origin/main:refs/heads/f"]);
    let slot = dir.parent().unwrap().join("wt-2-goose");
    git(&dir, &["worktree", "add", "-q", slot.to_str().unwrap(), "b"]);
    std::fs::create_dir_all(slot.join("tools/.metrics")).unwrap();
    std::fs::write(slot.join("tools/.metrics/crap.edn"), "{}\n").unwrap();
    gh_answers(&dir, &format!("echo {head}"), "true");
    assert_eq!(super::clean_up(&dir, "b", "main", "f", &head, false), Vec::<String>::new());
    assert_eq!(gh_calls(&dir), [GH_REF, GH_DELETE]);
    assert_eq!(git(&slot, &["branch", "--show-current"]), "");
    assert!(!has_branch(&dir, "b"));
}

#[test]
fn clean_up_keeps_the_branch_of_a_slot_git_cannot_free() {
    let (dir, head) = merged("slot-locked-index");
    let slot = dir.parent().unwrap().join("wt-1");
    git(&dir, &["worktree", "add", "-q", slot.to_str().unwrap(), "b"]);
    std::fs::write(slot.join("new.txt"), "new\n").unwrap();
    std::fs::write(dir.join(".git/worktrees/wt-1/index.lock"), "").unwrap();
    let path = super::real(&slot).display().to_string();
    let notes = super::clean_up(&dir, "b", "main", "main", &head, true);
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(notes[0].starts_with(&format!("The working tree at {path} was not freed: ")) && notes[0].ends_with(". Its branch `b` was kept."), "{notes:?}");
    assert_eq!(git(&slot, &["branch", "--show-current"]), "b");
    assert!(slot.join("new.txt").exists());
    assert!(has_branch(&dir, "b"));
}

#[test]
fn clean_up_names_the_reason_a_locked_working_tree_was_not_removed() {
    let (dir, head) = merged("worktree-locked");
    let wt = dir.parent().unwrap().join("wt");
    git(&dir, &["worktree", "add", "-q", wt.to_str().unwrap(), "b"]);
    git(&dir, &["worktree", "lock", "--reason", "held by test", wt.to_str().unwrap()]);
    let path = super::real(&wt).display().to_string();
    let notes = super::clean_up(&dir, "b", "main", "main", &head, true);
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(notes[0].starts_with(&format!("The working tree at {path} was not removed: ")) && notes[0].contains("locked"), "{notes:?}");
    assert!(wt.exists());
}

#[test]
fn clean_up_notes_a_local_branch_git_will_not_delete() {
    let (dir, head) = merged("locked");
    std::fs::write(dir.join(".git/refs/heads/b.lock"), "").unwrap();
    let notes = super::clean_up(&dir, "b", "main", "main", &head, true);
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(notes[0].starts_with("The local branch `b` was not deleted: "), "{notes:?}");
    assert!(has_branch(&dir, "b"));
}

fn rank(query: &str, repos: &[&str]) -> Vec<String> {
    rank_repos(query, repos.iter().map(|r| r.to_string()).collect())
}

#[test]
fn rank_repos_orders_by_tier() {
    let repos = ["acme/widgets", "acme/harness-ui", "will/my-harness", "will/hxarxnxexsxs", "will/harnes", "will/other"];
    // Name prefix, then owner/name substring, then letters in order, then a typo.
    assert_eq!(rank("harness", &repos), ["acme/harness-ui", "will/my-harness", "will/hxarxnxexsxs", "will/harnes"]);
}

#[test]
fn rank_repos_ignores_case_and_matches_the_owner() {
    assert_eq!(rank("ACME/W", &["will/x", "Acme/Widgets"]), ["Acme/Widgets"]);
    assert_eq!(rank("acme", &["will/x", "acme/x"]), ["acme/x"]);
}

#[test]
fn rank_repos_typo_thresholds() {
    // Under 3 letters: no typos.
    assert!(rank("xb", &["o/ab"]).is_empty());
    // 3 and 4 letters: one typo, not two.
    assert_eq!(rank("hxrn", &["o/harness"]), ["o/harness"]);
    assert!(rank("hxxn", &["o/harness"]).is_empty());
    // From 5 letters: two typos, not three.
    assert_eq!(rank("hxxness", &["o/harness"]), ["o/harness"]);
    assert!(rank("hxxxess", &["o/harness"]).is_empty());
}

#[test]
fn rank_repos_typo_allows_a_length_change_of_one() {
    // A dropped letter and an extra letter, each against the name cut a letter longer or shorter.
    assert_eq!(rank("hrness", &["o/harness"]), ["o/harness"]);
    assert_eq!(rank("hazrnesq", &["o/harness"]), ["o/harness"]);
}

#[test]
fn rank_repos_counts_a_swap_as_one_edit() {
    assert_eq!(edit_distance(&['a', 'b'], &['b', 'a']), 1);
    // "ahrn" is "harn" with its first two letters swapped: one edit, within a 4-letter query's one typo.
    assert_eq!(rank("ahrn", &["o/harness"]), ["o/harness"]);
}

#[test]
fn rank_repos_ties_keep_input_order() {
    assert_eq!(rank("a", &["o/ab", "o/aa", "o/ac"]), ["o/ab", "o/aa", "o/ac"]);
}

#[test]
fn rank_repos_handles_non_ascii() {
    assert_eq!(rank("élan", &["o/élanx", "o/ëlan"]), ["o/élanx", "o/ëlan"]);
    assert!(rank("日本語の", &["o/日本"]).is_empty());
}

fn line(kind: &'static str, text: &str, old: Option<u32>, new: Option<u32>) -> super::DiffLine {
    super::DiffLine { kind, text: text.into(), old, new }
}

#[test]
fn parse_diff_numbers_the_lines_of_each_hunk() {
    let text = "diff --git a/src/a.rs b/src/a.rs\nindex 1..2 100644\n--- a/src/a.rs\n+++ b/src/a.rs\n@@ -3,3 +3,3 @@ fn a() {\n keep\n-old\n+new\n\\ No newline at end of file\n@@ -20 +20,2 @@\n x\n+y\n";
    let files = super::parse_diff(text);
    assert_eq!(files.len(), 1);
    let f = &files[0];
    assert_eq!((f.path.as_str(), f.from.as_str(), f.status, f.binary, f.add, f.del, f.left), ("src/a.rs", "src/a.rs", "", false, 2, 1, 0));
    assert_eq!(
        f.lines,
        [
            line("hunk", "@@ -3,3 +3,3 @@ fn a() {", None, None),
            line("ctx", " keep", Some(3), Some(3)),
            line("del", "-old", Some(4), None),
            line("add", "+new", None, Some(4)),
            line("hunk", "@@ -20 +20,2 @@", None, None),
            line("ctx", " x", Some(20), Some(20)),
            line("add", "+y", None, Some(21)),
        ]
    );
}

#[test]
fn parse_diff_reads_added_deleted_renamed_and_binary_files() {
    let text = "diff --git a/new.txt b/new.txt\nnew file mode 100644\n--- /dev/null\n+++ b/new.txt\n@@ -0,0 +1 @@\n+hi\n\
diff --git a/gone.txt b/gone.txt\ndeleted file mode 100644\n--- a/gone.txt\n+++ /dev/null\n@@ -1 +0,0 @@\n-bye\n\
diff --git a/old name.rs b/new name.rs\nsimilarity index 90%\nrename from old name.rs\nrename to new name.rs\n\
diff --git a/logo.png b/logo.png\nindex 1..2 100644\nBinary files a/logo.png and b/logo.png differ\n\
diff --git a/raw.bin b/raw.bin\nGIT binary patch\n";
    let files = super::parse_diff(text);
    let summary: Vec<_> = files.iter().map(|f| (f.path.as_str(), f.from.as_str(), f.status, f.binary, f.add, f.del)).collect();
    assert_eq!(
        summary,
        [
            ("new.txt", "new.txt", "added", false, 1, 0),
            ("gone.txt", "gone.txt", "deleted", false, 0, 1),
            ("new name.rs", "old name.rs", "renamed", false, 0, 0),
            ("logo.png", "logo.png", "", true, 0, 0),
            ("raw.bin", "raw.bin", "", true, 0, 0),
        ]
    );
    assert_eq!(files[0].lines[1], line("add", "+hi", None, Some(1)));
    assert_eq!(files[1].lines[1], line("del", "-bye", Some(1), None));
}

#[test]
fn parse_diff_ignores_text_before_the_first_file_and_keeps_an_odd_header_whole() {
    let files = super::parse_diff("junk\n+not a line\ndiff --git odd\n");
    assert_eq!(files.len(), 1);
    assert_eq!((files[0].path.as_str(), files[0].from.as_str()), ("diff --git odd", "diff --git odd"));
    assert!(files[0].lines.is_empty());
}

#[test]
fn parse_diff_reads_header_lines_inside_a_hunk_as_lines_and_starts_each_file_in_its_header() {
    let files = super::parse_diff("diff --git a/a b/a\n@@ -1 +1 @@\n-new file\ndiff --git a/b b/b\nnew file mode 1\n");
    assert_eq!((files[0].status, files[0].del), ("", 1));
    assert_eq!(files[0].lines[1], line("del", "-new file", Some(1), None));
    assert_eq!((files[1].status, files[1].lines.len()), ("added", 0));
}

#[test]
fn parse_diff_counts_a_bad_hunk_header_from_zero() {
    let f = &super::parse_diff("diff --git a/a b/a\n@@ -x +y @@\n+z\n")[0];
    assert_eq!(f.lines[1], line("add", "+z", None, Some(0)));
}

#[test]
fn parse_diff_caps_lines_per_file_and_in_all() {
    let file = |name: &str, n: usize| format!("diff --git a/{name} b/{name}\n@@ -1 +1,{n} @@\n{}", "+x\n".repeat(n));
    // 7 files of 600 lines: each draws 500 (plus its hunk line) until 3000 are drawn in all.
    let text: String = (0..7).map(|i| file(&format!("f{i}"), 600)).collect();
    let files = super::parse_diff(&text);
    let drawn: Vec<_> = files.iter().map(|f| (f.lines.len(), f.left, f.add)).collect();
    assert_eq!(drawn, [(500, 101, 600), (500, 101, 600), (500, 101, 600), (500, 101, 600), (500, 101, 600), (500, 101, 600), (0, 601, 600)]);
    let total: usize = files.iter().map(|f| f.lines.len()).sum();
    assert_eq!(total, super::TOTAL_LINES);
}

#[test]
fn parse_diff_serializes_as_the_front_end_reads_it() {
    let v = super::files_value("diff --git a/a b/a\n@@ -1 +1 @@\n-p\n+q\n");
    assert_eq!(
        v,
        serde_json::json!([{ "path": "a", "from": "a", "status": "", "binary": false, "add": 1, "del": 1, "left": 0, "lines": [
            { "kind": "hunk", "text": "@@ -1 +1 @@" },
            { "kind": "del", "text": "-p", "old": 1 },
            { "kind": "add", "text": "+q", "new": 1 },
        ] }])
    );
}

#[test]
fn reference_ok_takes_commits_and_branches_only() {
    for r in ["0123abcd", "main", "feat/x-1_2.3"] {
        assert!(reference_ok(r), "{r}");
    }
    for r in ["", "a//b", "../main", "a/./b", "main?x=1", "a b", "/main", "main/"] {
        assert!(!reference_ok(r), "{r}");
    }
}

#[test]
fn repo_path_ok_takes_paths_inside_the_repository_only() {
    for p in ["README.md", "docs/a b/c#1.md", "img/ü.png"] {
        assert!(repo_path_ok(p), "{p}");
    }
    for p in ["", "/etc/passwd", "a//b", "../x", "a/../b", "a/./b", "a\nb", "dir/"] {
        assert!(!repo_path_ok(p), "{p:?}");
    }
}

#[test]
fn percent_encode_keeps_only_unreserved_characters() {
    assert_eq!(percent_encode("a-Z_0.~"), "a-Z_0.~");
    assert_eq!(percent_encode("a b#?{owner}/ü"), "a%20b%23%3F%7Bowner%7D%2F%C3%BC");
}

#[test]
fn pull_request_files_refuse_bad_paths_and_types_before_gh_runs() {
    // A folder that does not exist: had `gh` run, the error would say so.
    let cwd = Path::new("/nonexistent-harness-test");
    assert_eq!(pull_request_text(cwd, "main", "../secret").unwrap_err(), "Not a file in this repository.");
    assert_eq!(pull_request_text(cwd, "a..b/..", "README.md").unwrap_err(), "Not a file in this repository.");
    assert_eq!(pull_request_file_image(cwd, "main", "logo.svg").unwrap_err(), "Only PNG, JPEG, GIF and WebP files are shown.");
    assert_eq!(pull_request_file_image(cwd, "main", "/abs/logo.png").unwrap_err(), "Not a file in this repository.");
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
fn branch_changes_compare_with_the_default_branch_from_where_the_branch_left_it() {
    let dir = branch_repo("branch-changes-default");
    let changes = branch_changes(&dir, "b").unwrap();
    assert_eq!(changes, serde_json::json!({ "base": "main", "files": [{ "path": "b.txt", "from": "b.txt", "status": "added" }] }));
}

#[test]
fn branch_changes_take_origin_head_and_its_remote_branch_over_the_local_one() {
    let dir = branch_repo("branch-changes-origin");
    // origin/trunk is where b left; the local trunk is at b's tip, so comparing with it would list nothing.
    git(&dir, &["update-ref", "refs/remotes/origin/trunk", "main~1"]);
    git(&dir, &["symbolic-ref", "refs/remotes/origin/HEAD", "refs/remotes/origin/trunk"]);
    git(&dir, &["branch", "trunk", "b"]);
    let changes = branch_changes(&dir, "b").unwrap();
    assert_eq!(changes["base"], "trunk");
    assert_eq!(changes["files"].as_array().unwrap().len(), 1);
}

#[test]
fn branch_changes_fail_without_the_branch_or_a_base() {
    let dir = branch_repo("branch-changes-missing");
    assert_eq!(branch_changes(&dir, "nope").unwrap_err(), "There is no branch nope here.");
    git(&dir, &["branch", "-qm", "main", "other"]);
    assert_eq!(branch_changes(&dir, "b").unwrap_err(), "This repository has no base branch to compare with.");
}

#[test]
fn choose_base_takes_the_pull_requests_base_while_it_is_here() {
    let dir = branch_repo("choose-base");
    git(&dir, &["branch", "parent", "b"]);
    assert_eq!(choose_base(&dir, Some("parent".into())).unwrap().name, "parent");
    // A base branch deleted after the merge falls back to the default branch; so does `master` without `main`.
    assert_eq!(choose_base(&dir, Some("gone".into())).unwrap().name, "main");
    git(&dir, &["branch", "-qm", "main", "master"]);
    assert_eq!(choose_base(&dir, None).unwrap().name, "master");
}

#[test]
fn name_status_reads_each_kind_of_change() {
    let files = name_status("M\0a.txt\0A\0new.txt\0D\0old.txt\0R087\0was.txt\0is.txt\0C100\0src.txt\0copy.txt\0");
    let shown: Vec<_> = files.iter().map(|f| serde_json::to_value(f).unwrap()).collect();
    assert_eq!(
        shown,
        [
            serde_json::json!({ "path": "a.txt", "from": "a.txt", "status": "" }),
            serde_json::json!({ "path": "new.txt", "from": "new.txt", "status": "added" }),
            serde_json::json!({ "path": "old.txt", "from": "old.txt", "status": "deleted" }),
            serde_json::json!({ "path": "is.txt", "from": "was.txt", "status": "renamed" }),
            serde_json::json!({ "path": "copy.txt", "from": "src.txt", "status": "" }),
        ]
    );
    assert!(name_status("").is_empty());
}

#[test]
fn branch_file_diff_draws_one_file_since_the_branch_left_its_base() {
    let dir = branch_repo("branch-file-diff");
    let tip = git(&dir, &["rev-parse", "b"]);
    let diff = branch_file_diff(&dir, "b", "b.txt", None).unwrap();
    assert_eq!(diff["base"], "main");
    assert_eq!(diff["head"], tip.as_str());
    assert_eq!(diff["file"]["status"], "added");
    assert_eq!(diff["file"]["lines"][1], serde_json::json!({ "kind": "add", "text": "+b", "new": 1 }));
    // m.txt changed on main after the branch left it, so the branch did not change it.
    assert_eq!(branch_file_diff(&dir, "b", "m.txt", None).unwrap()["file"], Value::Null);
}

#[test]
fn branch_file_diff_shows_a_rename_with_its_old_path() {
    let dir = branch_repo("branch-file-diff-rename");
    git(&dir, &["checkout", "-q", "b"]);
    git(&dir, &["mv", "a.txt", "z.txt"]);
    git(&dir, &["commit", "-qm", "mv"]);
    let file = &branch_file_diff(&dir, "b", "z.txt", Some("a.txt")).unwrap()["file"];
    assert_eq!((file["status"].as_str(), file["from"].as_str()), (Some("renamed"), Some("a.txt")));
    assert_eq!(branch_file_diff(&dir, "b", "../z.txt", None).unwrap_err(), "Not a file in this repository.");
    assert_eq!(branch_file_diff(&dir, "b", "z.txt", Some("/a.txt")).unwrap_err(), "Not a file in this repository.");
}

#[test]
fn parse_diff_whole_draws_every_line_of_a_file_past_the_caps() {
    let text = format!("diff --git a/f b/f\n@@ -1 +1,600 @@\n{}", "+x\n".repeat(600));
    let f = &super::parse_diff_whole(&text)[0];
    assert_eq!((f.lines.len(), f.left, f.add), (601, 0, 600));
    assert_eq!(super::parse_diff(&text)[0].left, 101);
}

#[test]
fn diff_too_large_knows_githubs_refusal_of_a_large_diff() {
    assert!(super::diff_too_large("gh: Sorry, the diff exceeded the maximum number of files (300). (HTTP 406)"));
    assert!(super::diff_too_large("HTTP 406: Not Acceptable"));
    assert!(super::diff_too_large("Sorry, the diff exceeded the maximum number of lines (20000)"));
    assert!(!super::diff_too_large("HTTP 404: Not Found"));
}

#[test]
fn listed_files_read_githubs_list_as_a_diff() {
    let entries = [
        serde_json::json!({ "filename": "a.rs", "status": "modified", "additions": 1, "deletions": 1, "patch": "@@ -1 +1 @@\n-p\n+q" }),
        serde_json::json!({ "filename": "new.rs", "status": "added", "additions": 1, "deletions": 0, "patch": "@@ -0,0 +1 @@\n+n" }),
        serde_json::json!({ "filename": "old.rs", "status": "removed", "additions": 0, "deletions": 1, "patch": "@@ -1 +0,0 @@\n-o" }),
        serde_json::json!({ "filename": "is.rs", "previous_filename": "was.rs", "status": "renamed", "additions": 0, "deletions": 0 }),
        serde_json::json!({ "filename": "big.rs", "status": "modified", "additions": 9000, "deletions": 1000 }),
        serde_json::json!({ "filename": "logo.png", "status": "added", "additions": 0, "deletions": 0 }),
    ];
    let files = super::listed_files(&entries, super::CAPPED);
    let shown: Vec<_> = files.iter().map(|f| (f.path.as_str(), f.from.as_str(), f.status, f.binary, f.add, f.del, f.lines.len(), f.left)).collect();
    assert_eq!(
        shown,
        [
            ("a.rs", "a.rs", "", false, 1, 1, 3, 0),
            ("new.rs", "new.rs", "added", false, 1, 0, 2, 0),
            ("old.rs", "old.rs", "deleted", false, 0, 1, 2, 0),
            ("is.rs", "was.rs", "renamed", false, 0, 0, 0, 0),
            ("big.rs", "big.rs", "", false, 9000, 1000, 0, 10000),
            ("logo.png", "logo.png", "added", true, 0, 0, 0, 0),
        ]
    );
    assert_eq!(files[0].lines[2], line("add", "+q", None, Some(1)));
}

#[test]
fn listed_files_draw_within_the_caps_they_are_given() {
    let patch = format!("@@ -1 +1,600 @@\n{}", "+x\n".repeat(600));
    let entries = [serde_json::json!({ "filename": "f", "status": "modified", "additions": 600, "deletions": 0, "patch": patch })];
    assert_eq!(super::listed_files(&entries, super::CAPPED)[0].left, 101);
    assert_eq!(super::listed_files(&entries, super::WHOLE)[0].left, 0);
}

/// A repository whose fake `gh` runs `script` (shell, with `gh`'s arguments in `$*`) for every call but a deletion.
fn gh_repo(name: &str, script: &str) -> PathBuf {
    fake_gh_on_path();
    let dir = branch_repo(name);
    std::fs::write(dir.join(".git/gh-ref"), script).unwrap();
    dir
}

/// `n` added lines of a file `f` in a unified diff.
fn long_diff(n: usize) -> String {
    format!("diff --git a/f b/f\n@@ -0,0 +1,{n} @@\n{}", "+x\n".repeat(n))
}

#[test]
fn pull_request_file_diff_gives_every_line_of_one_file() {
    let diff = format!("diff --git a/a b/a\n@@ -1 +1 @@\n-p\n+q\n{}", long_diff(600));
    let dir = gh_repo("pr-file-diff", &format!("cat <<'END'\n{diff}END\n"));
    let file = &super::pull_request_file_diff(&dir, 5, "f").unwrap()["file"];
    assert_eq!((file["lines"].as_array().unwrap().len(), &file["left"]), (601, &Value::from(0)));
    assert_eq!(super::pull_request_file_diff(&dir, 5, "none").unwrap()["file"], Value::Null);
    assert_eq!(gh_calls(&dir)[0], "api -H Accept: application/vnd.github.diff repos/{owner}/{repo}/pulls/5");
}

#[test]
fn pull_request_file_diff_passes_on_any_other_failure() {
    let dir = gh_repo("pr-file-diff-fails", "echo 'HTTP 404: Not Found' >&2; exit 1\n");
    assert_eq!(super::pull_request_file_diff(&dir, 5, "f").unwrap_err(), "HTTP 404: Not Found");
}

/// A fake `gh` refusing the pull request's diff for its size, listing `files` (JSON lines) and answering `refs` for
/// the pull request's base and head.
fn too_large(files: &str, refs: &str) -> String {
    format!(
        "case \"$*\" in\n*vnd.github.diff*) echo 'Sorry, the diff exceeded the maximum number of files (300). (HTTP 406)' >&2; exit 1 ;;\n\
*pulls/5/files*) cat <<'END'\n{files}\nEND\n;;\n*pulls/5*) echo '{refs}' ;;\nesac\n"
    )
}

#[test]
fn pull_request_file_diff_takes_the_patch_from_the_file_list_of_a_diff_too_large() {
    let patch = format!("@@ -0,0 +1,600 @@{}", "\\n+x".repeat(600));
    let files = format!(r#"{{"filename":"f","status":"added","additions":600,"deletions":0,"patch":"{patch}"}}"#);
    let dir = gh_repo("pr-file-diff-listed", &too_large(&files, ""));
    let file = &super::pull_request_file_diff(&dir, 5, "f").unwrap()["file"];
    assert_eq!((file["status"].as_str(), file["lines"].as_array().unwrap().len()), (Some("added"), 601));
    assert_eq!(super::pull_request_file_diff(&dir, 5, "none").unwrap()["file"], Value::Null);
}

#[test]
fn pull_request_file_diff_reads_a_file_github_sends_no_patch_for_from_the_repository() {
    let entry = r#"{"filename":"b.txt","status":"added","additions":1,"deletions":0}"#;
    let dir = gh_repo("pr-file-diff-local", "");
    let (base, head) = (git(&dir, &["rev-parse", "main"]), git(&dir, &["rev-parse", "b"]));
    std::fs::write(dir.join(".git/gh-ref"), too_large(entry, &format!("{base}...{head}"))).unwrap();
    let file = &super::pull_request_file_diff(&dir, 5, "b.txt").unwrap()["file"];
    assert_eq!(file["lines"][1], serde_json::json!({ "kind": "add", "text": "+b", "new": 1 }));
    // A file with nothing to draw needs no lines from the repository.
    let png = r#"{"filename":"logo.png","status":"added","additions":0,"deletions":0}"#;
    std::fs::write(dir.join(".git/gh-ref"), too_large(png, "")).unwrap();
    assert_eq!(super::pull_request_file_diff(&dir, 5, "logo.png").unwrap()["file"]["binary"], true);
}

#[test]
fn pull_request_file_diff_says_when_the_repository_lacks_the_commits() {
    let entry = r#"{"filename":"b.txt","status":"added","additions":1,"deletions":0}"#;
    let dir = gh_repo("pr-file-diff-missing", &too_large(entry, &format!("{0}...{0}", "ab".repeat(20))));
    assert!(super::pull_request_file_diff(&dir, 5, "b.txt").unwrap_err().starts_with("GitHub does not send the diff of a file this large"));
    std::fs::write(dir.join(".git/gh-ref"), too_large(entry, "--output=x")).unwrap();
    assert_eq!(super::pull_request_file_diff(&dir, 5, "b.txt").unwrap_err(), "GitHub gave an odd base and head: --output=x");
}

#[test]
fn pull_request_diff_lists_the_files_of_a_diff_too_large() {
    let files = r#"{"filename":"a.rs","status":"modified","additions":1,"deletions":0,"patch":"@@ -1 +1,2 @@\n a\n+b"}"#;
    let view = r#"{"number":5,"headRefOid":"abc","baseRefName":"main","headRefName":"b","author":{"login":"x"}}"#;
    let script = too_large(files, "").replace("case \"$*\" in\n", &format!("case \"$*\" in\n\"pr view\"*) echo '{view}' ;;\n"));
    let dir = gh_repo("pr-diff-too-large", &script);
    let pr = super::pull_request_diff(&dir, 5).unwrap();
    assert_eq!(pr["files"][0]["path"], "a.rs");
    assert_eq!(pr["files"][0]["lines"][2], serde_json::json!({ "kind": "add", "text": "+b", "new": 2 }));
    // Any other failure of the diff fails the view.
    let other = script.replace("Sorry, the diff exceeded the maximum number of files (300). (HTTP 406)", "HTTP 500: Server Error");
    std::fs::write(dir.join(".git/gh-ref"), other).unwrap();
    assert_eq!(super::pull_request_diff(&dir, 5).unwrap_err(), "HTTP 500: Server Error");
}

#[test]
fn a_review_asked_of_someone_but_me_is_awaited() {
    let me = Some("me");
    let asked = |v: serde_json::Value| awaiting_review(&v, me);
    assert!(asked(serde_json::json!([{ "login": "other" }])));
    assert!(asked(serde_json::json!([{ "login": "me" }, { "login": "other" }])));
    assert!(asked(serde_json::json!([{ "name": "team" }])));
    assert!(!asked(serde_json::json!([{ "login": "me" }])));
    assert!(!asked(serde_json::json!([])));
    assert!(!asked(serde_json::Value::Null));
    assert!(awaiting_review(&serde_json::json!([{ "login": "me" }]), None));
}
