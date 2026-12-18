//! The limits that make a project's queue full.

use super::*;

fn queue_git(d: &Path, args: &[&str]) {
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
        .current_dir(d)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// A queued item of project `project`, changed by `set`.
fn queued_with(id: i64, project: &str, set: impl FnOnce(&mut QueueItem)) -> QueueItem {
    let mut i = item(id, project, "queued");
    set(&mut i);
    i
}

const ROOMY: Allowed = Allowed {
    agents: 4,
    wip: 2,
    trees: 4,
};

#[test]
fn no_limit_is_full_while_there_is_room() {
    let items = vec![item(1, "a", "working"), item(2, "a", "queued")];
    assert_eq!(
        full_limits(&items, "a", false, &ROOMY, &|| Ok(3)),
        Ok(FullLimits::default())
    );
}

#[test]
fn every_worker_busy_fills_the_agents_limit() {
    let items = vec![
        item(1, "a", "working"),
        item(2, "b", "working"),
        item(3, "b", "checks"),
        item(4, "a", "queued"),
    ];
    let two = Allowed { agents: 2, ..ROOMY };
    // Workers waiting on their checks take no place.
    assert_eq!(
        full_limits(&items, "a", false, &two, &|| Ok(0)),
        Ok(FullLimits {
            agents: Some((2, 2)),
            ..Default::default()
        })
    );
}

#[test]
fn this_project_s_workers_fill_its_work_in_progress_limit() {
    let items = vec![
        item(1, "a", "working"),
        item(2, "a", "working"),
        item(3, "b", "working"),
        item(4, "a", "queued"),
    ];
    assert_eq!(
        full_limits(&items, "a", false, &ROOMY, &|| Ok(0)),
        Ok(FullLimits {
            wip: Some((2, 2)),
            ..Default::default()
        })
    );
    // Another project's workers do not count toward it.
    let b = vec![
        item(1, "a", "working"),
        item(2, "a", "working"),
        item(4, "b", "queued"),
    ];
    assert_eq!(
        full_limits(&b, "b", false, &ROOMY, &|| Ok(0)),
        Ok(FullLimits::default())
    );
}

#[test]
fn every_queue_working_tree_in_use_fills_the_trees_limit() {
    let items = vec![item(1, "a", "queued")];
    assert_eq!(
        full_limits(&items, "a", false, &ROOMY, &|| Ok(4)),
        Ok(FullLimits {
            trees: Some((4, 4)),
            ..Default::default()
        })
    );
    // A pool that cannot be read is an error.
    assert_eq!(
        full_limits(&items, "a", false, &ROOMY, &|| Err("no lsof".into())),
        Err("no lsof".into())
    );
}

#[test]
fn no_limit_shows_full_unless_an_item_could_start() {
    let none = Allowed {
        agents: 0,
        wip: 0,
        trees: 0,
    };
    let full = FullLimits {
        agents: Some((0, 0)),
        wip: Some((0, 0)),
        trees: Some((0, 0)),
    };
    assert_eq!(
        full_limits(&[item(1, "a", "queued")], "a", false, &none, &|| Ok(0)),
        Ok(full)
    );
    let not_waiting = [
        item(1, "a", "triaging"),
        item(2, "b", "queued"),
        queued_with(3, "a", |i| i.paused = true),
        queued_with(4, "a", |i| i.overnight = true),
        queued_with(5, "a", |i| i.kind = Some("merged".into())),
    ];
    for i in not_waiting {
        assert_eq!(
            full_limits(std::slice::from_ref(&i), "a", false, &none, &|| panic!(
                "the pool is read only when an item waits"
            )),
            Ok(FullLimits::default()),
            "{}",
            i.id
        );
    }
    // A paused queue starts nothing, so nothing waits on a limit.
    assert_eq!(
        full_limits(&[item(1, "a", "queued")], "a", true, &none, &|| Ok(0)),
        Ok(FullLimits::default())
    );
}

#[test]
fn queue_workers_and_conversations_both_count_toward_the_trees_in_use() {
    let home = std::env::temp_dir().join(format!(
        "harness-queue-test-{}-trees-in-use",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&home);
    let pool = crate::git::pool(&home);
    let repo = home.join("repo");
    std::fs::create_dir_all(&repo).unwrap();
    queue_git(&repo, &["init", "-q"]);
    queue_git(&repo, &["commit", "-q", "--allow-empty", "-m", "a"]);
    let slot = |name: &str, branch: &str| {
        let path = pool.join(name);
        queue_git(
            &repo,
            &[
                "worktree",
                "add",
                "-q",
                "-b",
                branch,
                path.to_str().unwrap(),
            ],
        );
        path.to_string_lossy().into_owned()
    };
    let holding = |id: i64, state: &str, tree: String| QueueItem {
        worktree: Some(tree),
        ..item(id, "a", state)
    };
    let items = vec![
        holding(1, "working", slot("wt-1-odd-yak", "one")),
        holding(2, "review", slot("wt-2-shy-owl", "two")),
        holding(3, "talking", slot("wt-3-dopey-cat", "three")),
    ];
    // A free slot, clean and on a branch, is not in use.
    slot("wt-4", "free");
    assert_eq!(pool_trees_in_use(&home, &items), Ok(3));
    // Uncommitted files keep a slot in use, as they do for a take.
    std::fs::write(pool.join("wt-4").join("draft.txt"), "x").unwrap();
    assert_eq!(pool_trees_in_use(&home, &items), Ok(4));
    let _ = std::fs::remove_dir_all(&home);
}

#[test]
fn full_limits_read_a_paused_project_or_one_below_the_agent_work_line_as_stopped() {
    let (c, p) = projects_db(&["a", "b", "c"]);
    let item = add_item(&c, &p[0], "queued");
    let agents = super::agents_at_once(&c).unwrap();
    set_working_limit(&c, &p[0], 1, agents).unwrap();
    let (items, stopped, allowed) = super::full_limits_inputs(&c, &p[0]).unwrap();
    assert_eq!(items.iter().map(|i| i.id).collect::<Vec<_>>(), vec![item]);
    assert!(!stopped);
    assert_eq!(
        (allowed.agents, allowed.wip, allowed.trees),
        (agents, 1, super::pool_size(&c).unwrap())
    );
    super::set_paused(&c, &p[1], true).unwrap();
    db::set_setting(
        &c,
        db::AGENT_LINE_BELOW,
        &serde_json::to_string(&[&p[2]]).unwrap(),
    )
    .unwrap();
    assert!(!super::full_limits_inputs(&c, &p[0]).unwrap().1);
    assert!(super::full_limits_inputs(&c, &p[1]).unwrap().1);
    assert!(super::full_limits_inputs(&c, &p[2]).unwrap().1);
}

#[test]
fn full_limits_report_a_database_they_cannot_read() {
    let c = rusqlite::Connection::open_in_memory().unwrap();
    assert!(super::full_limits_inputs(&c, "a").is_err());
}
