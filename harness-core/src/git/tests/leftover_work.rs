//! Leftover work in slots nobody holds: when it counts as idle, what a review reads, and deleting or saving it.

use super::*;

/// A slot on branch `left` with a changed and a new file, its repository and its pool.
fn slot_with_leftovers(name: &str) -> (PathBuf, PathBuf, PathBuf) {
    let (dir, root) = slot_setup(name);
    let slot = take(&dir, &root, Checkout::Branch("left"), NONE_HELD);
    std::fs::write(slot.join("a.txt"), "leftover\n").unwrap();
    std::fs::write(slot.join("new.txt"), "new\n").unwrap();
    (dir, root, slot)
}

fn idle_after(root: &Path, later: Duration, held: &dyn Fn(&Path) -> Option<String>) -> usize {
    idle_leftover_slots(root, LEFTOVER_IDLE, SystemTime::now() + later, held).unwrap().len()
}

const FOUR_HOURS: Duration = Duration::from_secs(4 * 3600);

#[test]
fn only_leftovers_nobody_holds_and_nobody_touched_for_three_hours_are_idle() {
    let (_, root, slot) = slot_with_leftovers("leftover-idle");
    assert_eq!(idle_after(&root, FOUR_HOURS, NONE_HELD), 1);
    assert_eq!(idle_after(&root, FOUR_HOURS / 2, NONE_HELD), 0, "touched two hours ago");
    assert_eq!(idle_after(&root, FOUR_HOURS, &|_| Some("T1".into())), 0, "held");
    let mut program = Command::new("sleep").arg("60").current_dir(&slot).spawn().unwrap();
    let with_program = idle_after(&root, FOUR_HOURS, NONE_HELD);
    program.kill().unwrap();
    program.wait().unwrap();
    assert_eq!(with_program, 0, "a program runs in it");
    // One file changed later than the rest.
    let file = std::fs::File::options().write(true).open(slot.join("new.txt")).unwrap();
    file.set_modified(SystemTime::now() + FOUR_HOURS / 2).unwrap();
    assert_eq!(idle_after(&root, FOUR_HOURS, NONE_HELD), 0);
    git(&slot, &["reset", "-q", "--hard"]);
    git(&slot, &["clean", "-fdq"]);
    assert_eq!(idle_after(&root, FOUR_HOURS, NONE_HELD), 0, "a clean slot has no leftovers");
    std::fs::remove_file(slot.join("a.txt")).unwrap();
    assert_eq!(idle_after(&root, FOUR_HOURS, NONE_HELD), 1, "a deleted file is a change");
}

#[test]
fn a_review_reads_the_leftovers_and_what_the_default_branch_did_to_their_files_since() {
    let (dir, _, slot) = slot_with_leftovers("leftover-read");
    commit(&dir, "other.txt", "elsewhere\n");
    commit(&dir, "a.txt", "on main\n");
    git(&dir, &["update-ref", "refs/remotes/origin/main", "main"]);
    let work = read_leftover_work(&slot).unwrap();
    assert_eq!(work.files, ["a.txt", "new.txt"]);
    assert!(work.diff.contains("+leftover") && work.diff.contains("+new"), "{}", work.diff);
    let since = default_branch_changes(&slot, &work).unwrap();
    assert!(since.contains("+on main") && !since.contains("elsewhere"), "{since}");
    // Commits on no branch are leftovers too.
    git(&slot, &["checkout", "-q", "--detach"]);
    git(&slot, &["commit", "-qm", "loose"]);
    assert_eq!(read_leftover_work(&slot).unwrap().files, ["a.txt", "new.txt"]);
    let none = LeftoverWork { files: Vec::new(), ..work };
    assert_eq!(default_branch_changes(&slot, &none).unwrap(), "");
}

#[test]
fn deleted_leftovers_leave_no_stash_and_free_the_slot() {
    let (dir, root, slot) = slot_with_leftovers("leftover-delete");
    let work = read_leftover_work(&slot).unwrap();
    assert_eq!(delete_leftover_work(&root, &slot, &work, &|_| Some("T1".into())), Err("T1 has taken it since".into()));
    std::fs::write(slot.join("new.txt"), "newer\n").unwrap();
    assert!(delete_leftover_work(&root, &slot, &work, NONE_HELD).is_err(), "changed since the review");
    assert_eq!(std::fs::read_to_string(slot.join("new.txt")).unwrap(), "newer\n");
    let work = read_leftover_work(&slot).unwrap();
    assert_eq!(delete_leftover_work(&root, &slot, &work, NONE_HELD), Ok(()));
    assert_eq!(git(&slot, &["status", "--porcelain"]), "");
    assert!(!slot.join("new.txt").exists());
    assert_eq!(git(&dir, &["stash", "list"]), "");
    assert_eq!(slots_in_use(&root, NONE_HELD), Ok(0));
}

#[test]
fn saved_leftovers_go_to_a_branch_and_a_stash_and_free_the_slot() {
    let (dir, root, slot) = slot_with_leftovers("leftover-save");
    git(&slot, &["checkout", "-q", "--detach"]);
    git(&slot, &["commit", "-qam", "loose"]);
    let work = read_leftover_work(&slot).unwrap();
    let place = save_leftover_work(&root, &slot, &work, NONE_HELD).unwrap();
    let branch = format!("leftover-{}", &work.head[..8]);
    assert!(branch_exists(&dir, &branch));
    let stash = git(&dir, &["rev-parse", "refs/stash"]);
    assert!(place.contains(&branch) && place.contains(&stash), "{place}");
    assert_eq!(git(&dir, &["show", &format!("{stash}:new.txt")]), "new");
    assert_eq!(slots_in_use(&root, NONE_HELD), Ok(0));
}
