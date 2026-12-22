//! Taking a working tree from a pool and checking out the work in it.

use super::*;

/// What a take may do besides use a free slot, and for whom.
#[derive(Clone, Copy)]
pub struct Need<'a> {
    /// How many slots the pool keeps (Settings' Working trees, queue.rs `pool_size`); only a "do it now" take adds more.
    pub size: usize,
    /// "Do it now": add a slot above `size` when none is free, if the disk has `LOW_DISK` free.
    pub grow: bool,
    /// A conversation: wait while the disk has less than `LOW_DISK` free.
    pub disk: bool,
    /// The disk's free bytes now; None when unknown, which counts as enough.
    pub free: Option<u64>,
    /// The name of the agent the slot is for (names.rs), which the slot's folder takes (`slot_name`); None for none.
    pub agent: Option<&'a str>,
}

/// What a take gives: a slot, or why there is none yet.
#[derive(Debug, PartialEq)]
pub enum Take {
    Got(PathBuf),
    Wait(String),
}

/// How the reason a take waits for disk space starts (`too_full`).
pub const DISK_TOO_FULL: &str = "the disk is too full";

/// Why nothing can be checked out for a repository whose default branch git does not know.
const NO_DEFAULT_BRANCH: &str =
    "The repository has no `origin/HEAD`, so its default branch is unknown.";

/// Why a take waits for disk space, with `free` bytes left.
pub(super) fn too_full(free: Option<u64>) -> String {
    format!(
        "{DISK_TOO_FULL}: {:.1} GB free, {} GB needed",
        free.unwrap_or(0) as f64 / 1e9,
        LOW_DISK / 1_000_000_000
    )
}

/// Takes a slot of pool `root` (shared by every repository) for the repository at `cwd`, checks `checkout` out there
/// and calls `hold` with it while the pool is still locked, so that `held` in the next take sees it. In order: a free
/// slot that last held this repository (the one with the wanted branch first), cleared with its build folders kept
/// (`clear_slot`); a new slot while the pool has fewer than `need.size`; a free slot of another repository, removed
/// there and added here; a slot above `need.size` when `need.grow` and the disk has room. Otherwise it waits, saying
/// who holds the slots or that the disk is too full. A slot is free when `busy` finds nothing. The slot is named for
/// `need.agent` (`slot_name`), renamed when it had another name.
pub fn take_slot(
    cwd: &Path,
    root: &Path,
    checkout: Checkout,
    need: Need,
    held: &dyn Fn(&Path) -> Option<String>,
    hold: &dyn Fn(&Path) -> Result<(), String>,
) -> Result<Take, String> {
    let room = need.free.is_none_or(|f| f >= LOW_DISK);
    if need.disk && !room {
        return Ok(Take::Wait(too_full(need.free)));
    }
    let _pool = lock_pool(root)?;
    let (slots, holders) = pool_holders(root, held)?;
    let default = default_branch(cwd).ok_or(NO_DEFAULT_BRANCH)?;
    let Some(slot) = choose_slot(
        cwd,
        root,
        &slots,
        &holders,
        checkout,
        &default,
        Need {
            grow: need.grow && room,
            ..need
        },
    )?
    else {
        return Ok(Take::Wait(explain_wait(need, &holders)));
    };
    let take = check_out_and_hold(slot, checkout, &format!("origin/{default}"), held, hold)?;
    if let Take::Got(slot) = &take {
        caches::link_cargo_target(root, slot);
    }
    Ok(take)
}

/// Checks `branch` out in `slot`, which the caller already holds, when `slot` is a slot of pool `root` for the
/// repository at `cwd` and `held` names no other holder; a new branch starts from GitHub's default branch. A slot that
/// has `branch` checked out stays as it is, and one with uncommitted files or commits on no branch is not reused. A
/// program running there, such as the caller's own shell, does not matter, so the slot keeps its name. Calls `hold` with
/// the slot while the pool is locked, as `take_slot` does. None when the slot cannot be reused: `take_slot` is next.
pub fn reuse_slot(
    cwd: &Path,
    root: &Path,
    slot: &Path,
    branch: &str,
    held: &dyn Fn(&Path) -> Option<String>,
    hold: &dyn Fn(&Path) -> Result<(), String>,
) -> Result<Option<Take>, String> {
    let _pool = lock_pool(root)?;
    let in_pool =
        slot.is_dir() && is_slot(slot) && slot.parent().is_some_and(|p| real(p) == real(root));
    if !in_pool || !holds_repository(slot, cwd) || held(slot).is_some() {
        return Ok(None);
    }
    if current_branch(slot).as_deref() == Some(branch) {
        hold(slot)?;
        return Ok(Some(Take::Got(slot.to_path_buf())));
    }
    if unsaved_work(slot).is_some() {
        return Ok(None);
    }
    let default = default_branch(cwd).ok_or(NO_DEFAULT_BRANCH)?;
    fetch_default(cwd, &default);
    check_out_and_hold(
        slot.to_path_buf(),
        Checkout::Branch(branch),
        &format!("origin/{default}"),
        held,
        hold,
    )
    .map(Some)
}

/// Why a take that found no slot waits: the disk is too full for a growing take (`need.grow`), else who or what holds
/// each slot (`holders`).
pub(super) fn explain_wait(need: Need, holders: &[Option<String>]) -> String {
    if need.grow {
        too_full(need.free)
    } else {
        all_in_use(holders)
    }
}

/// Frees local branch `branch` for `slot`, as git lets one working tree only have a branch
/// checked out: detaches it in the slot of a pool that has it, when that slot is free (`busy`). Err says who keeps it
/// there, or that a folder outside the pools has it.
pub(super) fn detach_branch_elsewhere(
    slot: &Path,
    branch: &str,
    held: &dyn Fn(&Path) -> Option<String>,
) -> Result<(), String> {
    let Some(other) = find_tree_with_branch(slot, branch) else {
        return Ok(());
    };
    if !is_slot(&other) {
        return Err(format!(
            "Branch {branch} is checked out in {}; switch that folder to another branch first.",
            other.display()
        ));
    }
    if let Some(who) = busy(&other, &process_folders()?, held) {
        let name = other.file_name().unwrap_or_default().to_string_lossy();
        return Err(format!(
            "Branch {branch} is open in {name}, kept there by {who}."
        ));
    }
    run("git", &other, &["checkout", "--quiet", "--detach"]).map(drop)
}

/// The working tree of `slot`'s repository, other than `slot`, that has local branch `branch` checked out.
pub(super) fn find_tree_with_branch(slot: &Path, branch: &str) -> Option<PathBuf> {
    let list = run("git", slot, &["worktree", "list", "--porcelain"]).ok()?;
    let head = format!("branch refs/heads/{branch}");
    list.split("\n\n")
        .filter(|tree| tree.lines().any(|l| l == head))
        .filter_map(|tree| {
            tree.lines()
                .next()?
                .strip_prefix("worktree ")
                .map(PathBuf::from)
        })
        .find(|p| real(p) != real(slot))
}

/// Checks `checkout` out in `slot` (`check_out_in_slot`), a local branch first freed where another slot has it
/// (`detach_branch_elsewhere`, which asks `held` who keeps that slot), and calls `hold` with it.
pub(super) fn check_out_and_hold(
    slot: PathBuf,
    checkout: Checkout,
    base: &str,
    held: &dyn Fn(&Path) -> Option<String>,
    hold: &dyn Fn(&Path) -> Result<(), String>,
) -> Result<Take, String> {
    if let Checkout::Branch(branch) = checkout {
        detach_branch_elsewhere(&slot, branch, held)?;
    }
    check_out_in_slot(&slot, checkout, base)?;
    hold(&slot)?;
    Ok(Take::Got(slot))
}

/// The slots of pool `root`, lowest number first, and who or what keeps each from being free (`busy`), None when free.
pub(super) fn pool_holders(
    root: &Path,
    held: &dyn Fn(&Path) -> Option<String>,
) -> Result<(Vec<PathBuf>, Vec<Option<String>>), String> {
    let folders = process_folders()?;
    let slots = pool_slots(root);
    let holders = slots.iter().map(|s| busy(s, &folders, held)).collect();
    Ok((slots, holders))
}

/// How many slots of pool `root` are not free, by the same test a take uses (`busy`).
pub fn slots_in_use(root: &Path, held: &dyn Fn(&Path) -> Option<String>) -> Result<usize, String> {
    Ok(pool_holders(root, held)?.1.iter().flatten().count())
}

/// Why a take waits when every slot is held, naming who or what holds each (`holders`, from `busy`).
pub(super) fn all_in_use(holders: &[Option<String>]) -> String {
    let names: Vec<&str> = holders.iter().flatten().map(String::as_str).collect();
    format!("all {} are in use: {}", holders.len(), names.join(", "))
}

/// Picks and readies the slot of pool `root` a take of the repository at `cwd` gets, in `take_slot`'s order, or None
/// when it must wait. `holders` is `busy`'s answer for each of `slots`; `need.grow`: a slot above `need.size` may be
/// added. A free slot is free of programs (`busy`), so it may be renamed for `need.agent`.
pub(super) fn choose_slot(
    cwd: &Path,
    root: &Path,
    slots: &[PathBuf],
    holders: &[Option<String>],
    checkout: Checkout,
    default: &str,
    need: Need,
) -> Result<Option<PathBuf>, String> {
    let free: Vec<&PathBuf> = slots
        .iter()
        .zip(holders)
        .filter(|(_, h)| h.is_none())
        .map(|(s, _)| s)
        .collect();
    if let Some(s) = own_free_slot(cwd, &free, checkout) {
        fetch_default(cwd, default);
        clear_slot(s, &format!("origin/{default}"))?;
        return rename_slot(s, need.agent, false).map(Some);
    }
    let named = |s: &Path| {
        slot_number(s)
            .map(|n| slot_name(root, n, need.agent))
            .unwrap_or_default()
    };
    if let Some(s) = free.first().filter(|_| slots.len() >= need.size) {
        let path = named(s);
        move_slot_here(cwd, s, &path, default)?;
        return Ok(Some(path));
    }
    if slots.len() >= need.size && !need.grow {
        return Ok(None);
    }
    let taken: Vec<usize> = slots.iter().filter_map(|s| slot_number(s)).collect();
    let n = (1..)
        .find(|n| !taken.contains(n) && !slot_name(root, *n, None).exists())
        .unwrap_or_default();
    let path = slot_name(root, n, need.agent);
    add_slot(cwd, &path, default)?;
    Ok(Some(path))
}

/// The slot of `free` whose repository is the one at `cwd`, the one with `checkout`'s branch checked out first.
pub(super) fn own_free_slot<'a>(
    cwd: &Path,
    free: &[&'a PathBuf],
    checkout: Checkout,
) -> Option<&'a PathBuf> {
    let wanted = match checkout {
        Checkout::Branch(b) => Some(b),
        Checkout::Detached(_) => None,
    };
    free.iter()
        .copied()
        .filter(|s| holds_repository(s, cwd))
        .min_by_key(|s| current_branch(s).as_deref() != wanted)
}

/// Whether `slot` is a working tree of the repository whose main checkout is `cwd`.
fn holds_repository(slot: &Path, cwd: &Path) -> bool {
    main_checkout(slot).is_some_and(|m| real(Path::new(&m)) == real(cwd))
}

/// The branch checked out in `slot`: empty when HEAD is detached, None when git cannot tell.
fn current_branch(slot: &Path) -> Option<String> {
    run("git", slot, &["branch", "--show-current"])
        .ok()
        .map(|b| b.trim().to_string())
}

/// Removes the free slot `slot` from the repository it holds and adds it again to the one at `cwd`, as `path` (its name
/// for its new holder).
pub(super) fn move_slot_here(
    cwd: &Path,
    slot: &Path,
    path: &Path,
    default: &str,
) -> Result<(), String> {
    let other = main_checkout(slot)
        .ok_or_else(|| format!("The repository of {} is gone.", slot.display()))?;
    remove_worktree(Path::new(&other), &slot.to_string_lossy())?;
    add_slot(cwd, path, default)
}

/// Adds a working tree of the repository at `cwd` at `path`, detached at GitHub's tip of its `default` branch.
pub(super) fn add_slot(cwd: &Path, path: &Path, default: &str) -> Result<(), String> {
    fetch_default(cwd, default);
    let _ = run("git", cwd, &["worktree", "prune"]);
    run(
        "git",
        cwd,
        &[
            "worktree",
            "add",
            "--quiet",
            "--detach",
            &path.to_string_lossy(),
            &format!("origin/{default}"),
        ],
    )
    .map(drop)
}

/// Fetches the `default` branch of the repository at `cwd`; failing is fine. Only once a slot is chosen: a waiting take
/// tries again every few seconds.
pub(super) fn fetch_default(cwd: &Path, default: &str) {
    let _ = run("git", cwd, &["fetch", "--quiet", "origin", default]);
}

/// Checks `checkout` out in `slot`: a pull request's branch detached at GitHub's tip; a local branch as it is; a new
/// branch from GitHub's of that name, or from `base` when GitHub has none.
pub(super) fn check_out_in_slot(slot: &Path, checkout: Checkout, base: &str) -> Result<(), String> {
    let git = |args: &[&str]| run("git", slot, args);
    match checkout {
        Checkout::Detached(b) => {
            let _ = git(&["fetch", "--quiet", "origin", b]);
            git(&["checkout", "--quiet", "--detach", &format!("origin/{b}")])?;
        }
        Checkout::Branch(b)
            if git(&[
                "rev-parse",
                "--verify",
                "--quiet",
                &format!("refs/heads/{b}"),
            ])
            .is_ok() =>
        {
            git(&["checkout", "--quiet", b])?;
        }
        Checkout::Branch(b) => {
            let _ = git(&["fetch", "--quiet", "origin", b]);
            let remote = format!("refs/remotes/origin/{b}");
            let from = if git(&["rev-parse", "--verify", "--quiet", &remote]).is_ok() {
                remote.as_str()
            } else {
                base
            };
            git(&["checkout", "--quiet", "--no-track", "-b", b, from])?;
        }
    }
    Ok(())
}

/// What a slot is taken for: a branch checked out there (made from the default branch if it does not exist), or a
/// branch on GitHub checked out detached, for a session working on a pull request whose branch may be checked out in
/// another working tree.
#[derive(Clone, Copy)]
pub enum Checkout<'a> {
    Branch(&'a str),
    Detached(&'a str),
}
