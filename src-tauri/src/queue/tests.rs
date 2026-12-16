use super::{agent_projects, Ahead, other_projects, other_projects_section, move_target, triage_move, record_triage_move, branch_base, checks_run, command_tail, kept_worktree, worker_prompt, covers, judge_message, triage_rules, first_message, free_branch, prompt_sections, front_position, holder, removed_slot_holders, oldest_first, conversations_turn, disk_stopped, restart_due, RESTART_AGAIN, conflict_brief, prs_description, CONFLICT_TITLE, open_conflict, join_conflict, model_unavailable, deklonk_ready, report_prs, report_repo, same_part, busy_branches, ready_to_merge, mark_ready, set_working_limit, to_start, working_limit, worker_cleanup_rules, moves_off_limit, worker_pool_size, conversation_pool_size, working_trees_total, WORKING_TREES_TOTAL, WORKER_TREES, recommended_agents, recommended_trees, conversation_rules, delivery, Delivery, announce_commands, runs_agent, has_stopped, turn_stopped, json_asking, idle_longest, sends_back_done, take_idle_tree, worker_in_turn, worker_checkout, mark_starting, SlotHooks};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::time::Instant;
use crate::db::{self, QueueItem};

#[test]
fn judge_message_refuses_a_description_without_a_passing_deklonk_table_or_a_long_diff() {
    let ready = "Why.\n\n| Function | Branches | Coverage | CRAP |\n|-|-|-|-|\n| `f` | 6 | 100% | 6.0 |";
    let pr = |body: &str| json!({"title": "feat: x", "body": body});
    let no_table = "The description has no deklonk Before and after table at 100% coverage and CRAP under 10.";
    assert_eq!(judge_message(5, &pr("No table."), "d"), Err(no_table));
    assert_eq!(judge_message(5, &json!({"title": "feat: x"}), "d"), Err(no_table));
    assert_eq!(judge_message(5, &pr(&ready.replace("100%", "90%")), "d"), Err(no_table));
    assert_eq!(judge_message(5, &pr(ready), &"x".repeat(super::JUDGE_MAX_DIFF + 1)), Err("The diff is too long to merge without the user."));
    assert_eq!(judge_message(5, &pr(ready), "+a"), Ok(format!("Pull request #5: feat: x\n\n## Description\n{ready}\n\n## Diff\n```diff\n+a\n```\n")));
}

#[test]
fn only_a_production_triager_is_told_to_end_the_brief_with_a_deklonk_step() {
    let coder = crate::personas::Persona { name: "coder".into(), description: "Writes\ncode".into(), model: String::new(), tools: String::new(), body: String::new(), role: String::new() };
    let fable = crate::personas::Persona { name: "fast".into(), model: "fable".into(), ..coder.clone() };
    let personas = [&coder, &fable];
    let prototype = triage_rules("You triage.", &personas, "", false);
    assert_eq!(prototype, "You triage.\n\nPersonas (name, own model, what it is for):\n- coder (the session's): Writes code\n- fast (fable): Writes code\n");
    let production = triage_rules("You triage.", &personas, "## Folders\n", true);
    assert!(production.starts_with(&format!("{prototype}\n## Folders\n\n## Production quality\n")), "{production}");
    for rule in ["`- [ ] Run /harness:deklonk on the files this changed`", "`- Run /harness:deklonk on the files this changed`", "itself a /harness:deklonk run or a clean-up"] {
        assert!(production.contains(rule), "{rule}");
        assert!(!prototype.contains(rule), "{rule}");
    }
}

#[test]
fn prompt_sections_lists_the_sources_in_the_order_claude_code_reads_them() {
    let root = std::env::temp_dir().join(format!("harness-raw-prompt-{}", std::process::id()));
    let (home, data, folder) = (root.join("home"), root.join("data"), root.join("work/repo"));
    for d in [home.join(".claude/rules"), data.clone(), folder.join(".claude")] {
        std::fs::create_dir_all(&d).unwrap();
    }
    let f = folder.to_string_lossy().into_owned();
    let records = super::sessions::records_dir(&home.join(".claude"), &f);
    std::fs::create_dir_all(records.join("memory")).unwrap();
    for (p, t) in [
        (data.join("launch-7.sh"), "exec claude --session-id s"),
        (data.join("worker-rules-7.md"), "rules"),
        (data.join("agents.json"), r#"{"coder":{"prompt":"persona"}}"#),
        (home.join(".claude/CLAUDE.md"), "global"),
        (home.join(".claude/rules/b.md"), "rule b"),
        (home.join(".claude/rules/a.md"), "rule a"),
        (root.join("work/CLAUDE.md"), "parent"),
        (folder.join("CLAUDE.md"), "project"),
        (records.join("memory/MEMORY.md"), "memory"),
        (records.join("s.jsonl"), "{\"type\":\"user\",\"message\":{\"content\":[{\"type\":\"text\",\"text\":\"first\"}]}}\n"),
    ] {
        std::fs::write(p, t).unwrap();
    }
    let out = prompt_sections(&home, &data, 7, Some("coder"), &f, Some("s"));
    let _ = std::fs::remove_dir_all(&root);
    let at = |t: &str| out.find(&format!("\n\n{t}\n")).unwrap_or_else(|| panic!("{t} missing from {out}"));
    let order = ["exec claude --session-id s", "rules", "persona", "global", "rule a", "rule b", "parent", "project", "memory", "first"].map(at);
    assert!(order.windows(2).all(|w| w[0] < w[1]), "{out}");
    assert!(out.starts_with("===== Command line: "));
}

#[test]
fn first_message_takes_a_plain_or_a_block_message() {
    assert_eq!(first_message("{\"type\":\"summary\"}\n{\"type\":\"user\",\"message\":{\"content\":\"hi\"}}").as_deref(), Some("hi"));
    assert_eq!(first_message("{\"type\":\"assistant\"}"), None);
}

#[test]
fn free_branch_adds_a_number_past_local_and_remote_branches() {
    let root = std::env::temp_dir().join(format!("harness-queue-test-{}-free-branch", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let (dir, origin) = (root.join("repo"), root.join("origin.git"));
    std::fs::create_dir_all(&dir).unwrap();
    let git = |d: &Path, args: &[&str]| {
        let out = std::process::Command::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@t", "-c", "init.defaultBranch=main", "-c", "commit.gpgsign=false"])
            .args(args)
            .current_dir(d)
            .output()
            .unwrap();
        assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    };
    git(&dir, &["init", "-q"]);
    git(&dir, &["commit", "-q", "--allow-empty", "-m", "a"]);
    assert_eq!(free_branch(&dir, "add-charts"), "add-charts");
    git(&root, &["init", "-q", "--bare", "origin.git"]);
    git(&dir, &["remote", "add", "origin", origin.to_str().unwrap()]);
    git(&dir, &["branch", "add-charts"]);
    // Only on GitHub: pushed, then deleted here.
    git(&dir, &["branch", "add-charts-2"]);
    git(&dir, &["push", "-q", "origin", "add-charts-2"]);
    git(&dir, &["branch", "-D", "add-charts-2"]);
    // A longer branch that ends the same does not count.
    git(&dir, &["push", "-q", "origin", "main:x/add-charts-3"]);
    assert_eq!(free_branch(&dir, "add-charts"), "add-charts-3");
    let _ = std::fs::remove_dir_all(&root);
}

fn item(id: i64, project: &str, state: &str) -> QueueItem {
    QueueItem {
        id,
        project_id: project.into(),
        position: id,
        state: state.into(),
        text: String::new(),
        images: vec![],
        description: None,
        persona: None,
        model: None,
        model_reason: None,
        size: None,
        overlaps: vec![],
        note: None,
        triager_session_id: None,
        error: None,
        created_at: String::new(),
        updated_at: String::new(),
        worker_pane: None,
        worker_session_id: None,
        branch: None,
        worktree: None,
        attempts: 0,
        worker_report: None,
        kind: None,
        pr_number: None,
        pr_url: None,
        category: None,
        pr_folder: None,
        checks_head: None,
        pr_failure: None,
        added_by: None,
        overnight: false,
        paused: false,
        agent_number: None,
        taken_tree: None,
        agent_name: None,
        no_automerge: false,
        fixed_model: None,
        automerge: false,
        automerge_reason: None,
        merged_prs: vec![],
        archived_at: None,
        deleted: false,
        mode: None,
        group_id: None,
        parent_id: None,
        spawn_type: None,
        spawn_kind: None,
        agent_kind: None,
        agent_folder: None,
        name: None,
        agent_written: false,
        waiting: None,
        waiting_since: None,
        step: None,
        starting: false,
        agent_working: false,
        agent_asking: false,
        agent_blocked: None,
        agent_asked: None,
        agent_tokens: None,
        agent_context_window: None,
        agent_previews: Vec::new(),
        deklonk: None,
        clarify: Vec::new(),
    }
}


#[test]
fn only_a_queued_item_whose_worker_do_it_now_is_starting_is_marked_starting() {
    let mut items = [item(1, "p", "queued"), item(2, "p", "queued"), item(3, "p", "working")];
    mark_starting(&mut items, &[1, 3].into_iter().collect());
    assert_eq!(items.map(|i| i.starting), [true, false, false]);
}

#[test]
fn a_pull_request_is_ready_once_checks_pass_with_no_draft_conflict_or_queue_work_on_its_branch() {
    let on = |id, state: &str, branch: &str| QueueItem { branch: Some(branch.into()), ..item(id, "p", state) };
    let items = [
        on(1, "working", "worked"),
        on(2, "checks", "kept"),
        on(3, "review", "deklonked"),
        // The deklonk item itself, its worker gone while its own checks run: still on its branch.
        QueueItem { kind: Some("deklonk".into()), parent_id: Some(3), ..on(4, "checks", "deklonk-3") },
        on(5, "review", "reviewed"),
        on(6, "done", "finished"),
        QueueItem { project_id: "other".into(), ..on(7, "working", "elsewhere") },
        // A deklonk item for a pull request no item opened, its own pull request open: it holds the one it cleans.
        QueueItem { kind: Some("deklonk".into()), merged_prs: vec![merged(9, "orphan")], ..on(8, "review", "deklonk-9") },
    ];
    let busy = busy_branches(&items, "p");
    assert_eq!(busy, ["worked", "kept", "deklonked", "deklonk-3", "orphan"]);
    let pr = |branch: &str| json!({"headRefName": branch, "checks": {"state": "passed"}, "isDraft": false, "mergeable": "MERGEABLE"});
    let with = |branch: &str, key: &str, v: Value| {
        let mut p = pr(branch);
        p[key] = v;
        p
    };
    assert!(ready_to_merge(&pr("reviewed"), &busy));
    assert!(ready_to_merge(&pr("elsewhere"), &busy));
    assert!(ready_to_merge(&with("x", "checks", json!({"state": "none"})), &busy));
    assert!(!ready_to_merge(&with("x", "isDraft", json!(true)), &busy));
    assert!(!ready_to_merge(&with("x", "state", json!("MERGED")), &busy));
    assert!(!ready_to_merge(&with("x", "mergeable", json!("CONFLICTING")), &busy));
    assert!(!ready_to_merge(&with("x", "checks", json!({"state": "pending"})), &busy));
    assert!(!ready_to_merge(&with("x", "checks", json!({"state": "failed"})), &busy));
    assert!(!ready_to_merge(&with("x", "awaitingReview", json!(true)), &busy));
    assert!(ready_to_merge(&with("x", "awaitingReview", json!(false)), &busy));
    for b in ["worked", "kept", "deklonked", "deklonk-3"] {
        assert!(!ready_to_merge(&pr(b), &busy), "{b}");
    }
    let mut list = json!([pr("reviewed"), pr("worked")]);
    mark_ready(&mut list, &busy);
    assert_eq!((&list[0]["readyToMerge"], &list[1]["readyToMerge"]), (&json!(true), &json!(false)));
}

#[test]
fn only_a_fable_worker_is_told_how_to_add_queue_items() {
    let rules = worker_cleanup_rules(Some("fable"));
    assert!(rules.contains("queue cleanup <file>") && rules.contains("Only when your item asks"));
    for model in [Some("opus"), Some("sonnet"), None] {
        assert_eq!(worker_cleanup_rules(model), "");
    }
}

#[test]
fn a_saved_merged_clean_up_never_starts_or_holds_the_queue() {
    let projects = vec!["a".to_string(), "b".to_string(), "c".to_string()];
    let merged = |id, project| QueueItem { kind: Some("merged".into()), pr_folder: Some("/r".into()), ..item(id, project, "queued") };
    let items = vec![merged(1, "a"), merged(2, "b"), item(3, "b", "queued"), item(4, "c", "queued")];
    // Project a has only the old clean-up, so b comes first and c, below it, takes the spare places.
    assert_eq!(to_start(&projects, &items, &|_| usize::MAX, 5, false, &|_| Vec::new()), (vec![3, 4], Some(("b".into(), 1))));
}

#[test]
fn spare_places_pass_down_the_projects_in_order() {
    let projects = vec!["a".to_string(), "b".to_string(), "c".to_string()];
    let items = vec![item(1, "a", "queued"), item(2, "a", "queued"), item(3, "b", "queued"), item(4, "c", "queued")];
    // a's items take places first, then b's, then c's.
    assert_eq!(to_start(&projects, &items, &|_| usize::MAX, 5, false, &|_| Vec::new()), (vec![1, 2, 3, 4], Some(("a".into(), 2))));
    assert_eq!(to_start(&projects, &items, &|_| usize::MAX, 3, false, &|_| Vec::new()), (vec![1, 2, 3], Some(("a".into(), 2))));
    assert_eq!(to_start(&projects, &items, &|_| usize::MAX, 2, false, &|_| Vec::new()), (vec![1, 2], Some(("a".into(), 2))));
    // A project with no items between two that have some passes nothing over.
    let gap = vec![item(1, "a", "queued"), item(4, "c", "queued")];
    assert_eq!(to_start(&projects, &gap, &|_| usize::MAX, 5, false, &|_| Vec::new()), (vec![1, 4], Some(("a".into(), 1))));
}

#[test]
fn a_held_item_in_the_first_project_passes_its_spare_agents_to_the_second_then_the_third() {
    let projects = vec!["a".to_string(), "b".to_string(), "c".to_string()];
    let items = vec![item(1, "a", "queued"), item(2, "a", "hold"), item(3, "a", "queued"), item(4, "b", "queued"), item(5, "c", "queued"), item(6, "c", "queued")];
    assert_eq!(to_start(&projects, &items, &|_| usize::MAX, 4, false, &|_| Vec::new()), (vec![1, 4, 5, 6], Some(("a".into(), 3))));
    // With fewer agents, the third project gets what the second leaves.
    assert_eq!(to_start(&projects, &items, &|_| usize::MAX, 3, false, &|_| Vec::new()).0, vec![1, 4, 5]);
}

#[test]
fn each_project_saves_its_own_work_in_progress_limit() {
    let c = db::open(":memory:").unwrap();
    assert_eq!(working_limit(&c, "a", 4).unwrap(), 4);
    set_working_limit(&c, "a", 9, 4).unwrap();
    assert_eq!(working_limit(&c, "a", 4).unwrap(), 4);
    set_working_limit(&c, "a", 3, 4).unwrap();
    // "Agents in parallel" lowered below the limit wins.
    assert_eq!(working_limit(&c, "a", 2).unwrap(), 2);
    // Another project's limit is its own.
    set_working_limit(&c, "b", 1, 4).unwrap();
    assert_eq!((working_limit(&c, "a", 4).unwrap(), working_limit(&c, "b", 4).unwrap()), (3, 1));
}

#[test]
fn a_project_with_no_saved_limit_starts_from_the_old_global_one() {
    let c = db::open(":memory:").unwrap();
    db::set_setting(&c, "queue_working_limit", "2").unwrap();
    assert_eq!(working_limit(&c, "a", 4).unwrap(), 2);
    assert_eq!(working_limit(&c, "a", 1).unwrap(), 1);
    set_working_limit(&c, "a", 3, 4).unwrap();
    assert_eq!((working_limit(&c, "a", 4).unwrap(), working_limit(&c, "b", 4).unwrap()), (3, 2));
}

#[test]
fn the_work_in_progress_limit_caps_how_many_of_a_project_s_items_start() {
    let projects = vec!["a".to_string()];
    let items = vec![item(1, "a", "queued"), item(2, "a", "queued")];
    assert_eq!(to_start(&projects, &items, &|_| 1, 4, false, &|_| Vec::new()).0, vec![1]);
    assert_eq!(to_start(&projects, &items, &|_| 0, 4, false, &|_| Vec::new()).0, Vec::<i64>::new());
}

#[test]
fn a_project_at_its_limit_does_not_stop_another_project_s_items() {
    let projects = vec!["a".to_string(), "b".to_string()];
    let items = vec![item(1, "a", "working"), item(2, "a", "queued"), item(3, "b", "queued"), item(4, "b", "queued")];
    let limit = |p: &str| if p == "a" { 1 } else { 4 };
    assert_eq!(to_start(&projects, &items, &limit, 4, false, &|_| Vec::new()).0, vec![3, 4]);
    // b's own limit counts only b's items.
    assert_eq!(to_start(&projects, &items, &|_| 1, 4, false, &|_| Vec::new()).0, vec![3]);
}

#[test]
fn with_every_agent_busy_no_project_starts_an_item() {
    let projects = vec!["a".to_string(), "b".to_string()];
    let items = vec![item(1, "a", "working"), item(2, "b", "working"), item(3, "a", "queued"), item(4, "b", "queued")];
    assert_eq!(to_start(&projects, &items, &|_| 4, 2, false, &|_| Vec::new()).0, Vec::<i64>::new());
    // One more agent: the first project's item takes it.
    assert_eq!(to_start(&projects, &items, &|_| 4, 3, false, &|_| Vec::new()).0, vec![3]);
}

#[test]
fn the_working_trees_split_into_a_worker_pool_and_a_conversation_pool() {
    let c = db::open(":memory:").unwrap();
    // Until set: 4 and 4.
    assert_eq!((worker_pool_size(&c).unwrap(), conversation_pool_size(&c).unwrap()), (4, 4));
    db::set_setting(&c, WORKING_TREES_TOTAL, "8").unwrap();
    db::set_setting(&c, WORKER_TREES, "6").unwrap();
    assert_eq!((worker_pool_size(&c).unwrap(), conversation_pool_size(&c).unwrap()), (6, 2));
    db::set_setting(&c, WORKER_TREES, "0").unwrap();
    assert_eq!((worker_pool_size(&c).unwrap(), conversation_pool_size(&c).unwrap()), (0, 8));
    // A split above the total gives the workers all of it; a total out of range is clamped to 4 to 16.
    db::set_setting(&c, WORKER_TREES, "12").unwrap();
    assert_eq!((worker_pool_size(&c).unwrap(), conversation_pool_size(&c).unwrap()), (8, 0));
    db::set_setting(&c, WORKING_TREES_TOTAL, "40").unwrap();
    assert_eq!(working_trees_total(&c).unwrap(), 16);
    db::set_setting(&c, WORKING_TREES_TOTAL, "2").unwrap();
    assert_eq!((worker_pool_size(&c).unwrap(), conversation_pool_size(&c).unwrap()), (4, 0));
}

#[test]
fn recommendations_give_one_agent_and_one_working_tree_per_4_gb() {
    assert_eq!(recommended_agents(36), 9);
    assert_eq!(recommended_agents(2), 1);
    assert_eq!(recommended_trees(123), 30);
    assert_eq!(recommended_trees(3), 0);
}

#[test]
fn running_workers_take_places_and_an_item_waits_for_the_ones_above_it() {
    let projects = vec!["a".to_string()];
    let items = vec![item(1, "b", "working"), item(2, "a", "queued")];
    assert_eq!(to_start(&projects, &items, &|_| usize::MAX, 2, false, &|_| Vec::new()).0, vec![2]);
    assert_eq!(to_start(&projects, &items, &|_| usize::MAX, 1, false, &|_| Vec::new()).0, Vec::<i64>::new());
    let below = vec![item(1, "a", "working"), item(2, "a", "queued")];
    assert_eq!(to_start(&projects, &below, &|_| usize::MAX, 4, false, &|_| Vec::new()).0, vec![2]);
}

#[test]
fn a_working_item_does_not_stop_the_items_below_it() {
    let projects = vec!["a".to_string()];
    let items = vec![item(1, "a", "working"), item(2, "a", "queued"), item(3, "a", "queued"), item(4, "a", "queued")];
    assert_eq!(to_start(&projects, &items, &|_| usize::MAX, 4, false, &|_| Vec::new()), (vec![2, 3, 4], Some(("a".into(), 4))));
    assert_eq!(to_start(&projects, &items, &|_| usize::MAX, 2, false, &|_| Vec::new()).0, vec![2]);
}

#[test]
fn two_queued_items_that_overlap_start_one_at_a_time() {
    let projects = vec!["a".to_string()];
    let items = vec![item(1, "a", "queued"), item(2, "a", "queued"), item(3, "a", "queued")];
    let files = |id: i64| match id {
        1 | 2 => vec!["src/queue.rs (to_start)".to_string()],
        _ => vec!["src/queue.rs (message)".to_string()],
    };
    assert_eq!(to_start(&projects, &items, &|_| usize::MAX, 4, false, &files).0, vec![1, 3]);
    // Once the first runs, the second still waits; when it has gone, the second starts.
    let running = vec![item(1, "a", "working"), item(2, "a", "queued")];
    assert_eq!(to_start(&projects, &running, &|_| usize::MAX, 4, false, &files).0, Vec::<i64>::new());
    assert_eq!(to_start(&projects, &running[1..], &|_| usize::MAX, 4, false, &files).0, vec![2]);
}

#[test]
fn same_part_matches_a_shared_path_and_part_name() {
    let f = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert!(!same_part(&f(&["src/a.rs (one)"]), &f(&["src/a.rs (two)"])));
    assert!(same_part(&f(&["src/a.rs (one, two)"]), &f(&["src/a.rs (two)"])));
    assert!(same_part(&f(&["src/a.rs"]), &f(&["src/a.rs (two)"])));
    assert!(!same_part(&f(&["src/a.rs"]), &f(&["src/b.rs"])));
    assert!(!same_part(&[], &f(&["src/a.rs"])));
}

#[test]
fn any_item_left_in_a_project_makes_it_the_first_and_lower_projects_take_the_spare_agents() {
    let projects = vec!["a".to_string(), "b".to_string(), "c".to_string()];
    for state in ["triaging", "working", "checks", "hold", "failed"] {
        let items = vec![item(1, "a", state), item(2, "c", "queued")];
        assert_eq!(to_start(&projects, &items, &|_| usize::MAX, 4, false, &|_| Vec::new()), (vec![2], Some(("a".into(), 1))), "{state}");
    }
    let idle = vec![item(1, "a", "hold"), item(4, "a", "failed"), item(2, "c", "queued")];
    assert_eq!(to_start(&projects, &idle, &|_| usize::MAX, 4, false, &|_| Vec::new()), (vec![2], Some(("a".into(), 2))));
}

#[test]
fn a_paused_item_does_not_start_and_the_items_below_it_do() {
    let projects = vec!["a".to_string()];
    let items = vec![QueueItem { paused: true, ..item(1, "a", "queued") }, item(2, "a", "queued"), item(3, "a", "queued")];
    assert_eq!(to_start(&projects, &items, &|_| usize::MAX, 4, false, &|_| Vec::new()).0, vec![2, 3]);
}

#[test]
fn an_untriaged_item_stops_the_items_below_it_and_lower_projects() {
    let projects = vec!["a".to_string(), "b".to_string()];
    let untriaged = vec![item(1, "a", "triaging"), item(2, "a", "queued"), item(3, "b", "queued")];
    // Lower projects are not stopped.
    assert_eq!(to_start(&projects, &untriaged, &|_| usize::MAX, 4, false, &|_| Vec::new()), (vec![3], Some(("a".into(), 2))));
    let triaged = vec![item(1, "a", "queued"), item(2, "a", "queued"), item(3, "b", "queued")];
    assert_eq!(to_start(&projects, &triaged, &|_| usize::MAX, 1, false, &|_| Vec::new()).0, vec![1]);
    // Items above it still start.
    let below = vec![item(1, "a", "queued"), item(2, "a", "triaging"), item(3, "a", "queued")];
    assert_eq!(to_start(&projects, &below, &|_| usize::MAX, 4, false, &|_| Vec::new()).0, vec![1]);
}

#[test]
fn a_held_item_stops_every_item_below_it_and_an_overlapping_one_does_not() {
    let projects = vec!["a".to_string()];
    let overlap = vec![item(9, "b", "working"), item(1, "a", "queued"), item(2, "a", "queued"), item(3, "a", "queued")];
    let files = |id: i64| if id == 9 || id == 1 { vec!["src/App.tsx (QueueRow)".to_string()] } else { Vec::new() };
    assert_eq!(to_start(&projects, &overlap, &|_| usize::MAX, 4, false, &files).0, vec![2, 3]);
    let held = vec![item(1, "a", "hold"), item(2, "a", "queued"), item(3, "a", "queued")];
    assert_eq!(to_start(&projects, &held, &|_| usize::MAX, 4, false, &|_| Vec::new()).0, Vec::<i64>::new());
    // Once the held item leaves the queue, the items below it start.
    assert_eq!(to_start(&projects, &held[1..], &|_| usize::MAX, 4, false, &|_| Vec::new()).0, vec![2, 3]);
}

#[test]
fn a_proposed_item_neither_starts_nor_counts_nor_holds_lower_items() {
    let projects = vec!["a".to_string(), "b".to_string()];
    let only = vec![item(1, "a", "proposed"), item(2, "b", "queued")];
    assert_eq!(to_start(&projects, &only, &|_| usize::MAX, 4, false, &|_| Vec::new()), (vec![2], Some(("b".into(), 1))));
    let above = vec![item(1, "a", "proposed"), item(2, "a", "queued"), item(3, "a", "queued")];
    assert_eq!(to_start(&projects, &above, &|_| usize::MAX, 2, false, &|_| Vec::new()), (vec![2, 3], Some(("a".into(), 2))));
}

#[test]
fn a_clarify_item_neither_starts_nor_counts_nor_holds_lower_items() {
    let projects = vec!["a".to_string(), "b".to_string()];
    let only = vec![item(1, "a", "clarify"), item(2, "b", "queued")];
    assert_eq!(to_start(&projects, &only, &|_| usize::MAX, 4, false, &|_| Vec::new()), (vec![2], Some(("b".into(), 1))));
    let above = vec![item(1, "a", "clarify"), item(2, "a", "queued")];
    assert_eq!(to_start(&projects, &above, &|_| usize::MAX, 4, false, &|_| Vec::new()), (vec![2], Some(("a".into(), 1))));
}

#[test]
fn a_project_left_out_of_to_start_neither_starts_nor_holds_lower_projects() {
    // A paused project is left out of `projects`; its running worker still takes a place.
    let projects = vec!["b".to_string()];
    let items = vec![item(1, "a", "queued"), item(2, "a", "working"), item(3, "b", "queued"), item(4, "b", "queued")];
    assert_eq!(to_start(&projects, &items, &|_| usize::MAX, 2, false, &|_| Vec::new()), (vec![3], Some(("b".into(), 2))));
}

#[test]
fn a_slot_is_held_by_another_live_item_only() {
    let at = |id, state: &str, w: &str| QueueItem { worktree: Some(w.into()), name: Some(format!("item {id}")), ..item(id, "p", state) };
    let slot = Path::new("/nowhere/wt-1");
    let items = [at(1, "talking", "/nowhere/wt-1"), at(2, "done", "/nowhere/wt-2"), at(3, "checks", "/nowhere/wt-3")];
    assert_eq!(holder(&items, 9, slot).as_deref(), Some("T1 item 1"));
    // An item's own slot does not stop it from taking that slot again.
    assert_eq!(holder(&items, 1, slot), None);
    // A finished item holds nothing.
    assert_eq!(holder(&items, 9, Path::new("/nowhere/wt-2")), None);
    assert!(holder(&items, 9, Path::new("/nowhere/wt-3")).is_some());
    // A slot is held under its old name and its name for an agent alike, but not another pool's of that number.
    assert!(holder(&items, 9, Path::new("/nowhere/wt-1-odd-yak")).is_some());
    let named = [at(6, "working", "/nowhere/wt-5-plucky-otter")];
    assert!(holder(&named, 9, Path::new("/nowhere/wt-5")).is_some());
    assert_eq!(holder(&named, 9, Path::new("/elsewhere/wt-5-plucky-otter")), None);
    assert_eq!(holder(&named, 9, Path::new("/nowhere/wt-6-plucky-otter")), None);
    // A conflict item holds each pull request's own working tree it resolves in.
    let own = db::MergedPr { worktree: Some("/nowhere/wt-4".into()), ..merged(5, "b") };
    let conflict = [QueueItem { merged_prs: vec![own], ..item(4, "p", "working") }];
    assert!(holder(&conflict, 9, Path::new("/nowhere/wt-4")).is_some());
    assert_eq!(holder(&conflict, 4, Path::new("/nowhere/wt-4")), None);
}

#[test]
fn stale_records_of_a_slot_hold_nothing() {
    let at = |id, state: &str, w: &str| QueueItem { worktree: Some(w.into()), ..item(id, "p", state) };
    // An archived item's worker is closed, whatever state it was archived in.
    let archived = [QueueItem { archived_at: Some("2026-12-14T03:39:50Z".into()), ..at(1, "checks", "/nowhere/wt-6-windy-calf") }];
    assert_eq!(holder(&archived, 9, Path::new("/nowhere/wt-6-windy-calf")), None);
    // A record under another agent's name of the slot: the slot changed hands since, renamed for its new holder.
    let renamed = [at(2, "review", "/nowhere/wt-6-cushy-gecko")];
    assert_eq!(holder(&renamed, 9, Path::new("/nowhere/wt-6-noble-sole")), None);
    assert!(holder(&renamed, 9, Path::new("/nowhere/wt-6-cushy-gecko")).is_some());
}

#[test]
fn waiters_are_served_oldest_first() {
    let waits = |id, since| QueueItem { waiting: Some("all 4 are in use".into()), waiting_since: Some(since), ..item(id, "p", "queued") };
    let items = [item(1, "p", "queued"), waits(2, 200), waits(3, 100), waits(4, 300)];
    // `to_start` picked 1, 2 and 3 in queue order; "do it now" item 4 waits too.
    assert_eq!(oldest_first(&[1, 2, 3], &[4], &items), vec![3, 2, 4, 1]);
    assert_eq!(oldest_first(&[1, 3], &[3], &items), vec![3, 1]);
}

#[test]
fn a_conversation_takes_a_slot_only_when_no_other_has_waited_longer() {
    let waits = |id, state: &str, since| QueueItem { waiting_since: Some(since), ..item(id, "p", state) };
    let now = 10_000;
    let items = [waits(1, "talking", now - 60), waits(2, "talking", now - 30), item(3, "p", "talking"), waits(4, "queued", now - 600)];
    assert!(conversations_turn(&items, 1, now));
    assert!(!conversations_turn(&items, 2, now));
    // One that has not waited yet goes behind both; a worker's wait is another pool's.
    assert!(!conversations_turn(&items, 3, now));
    assert!(conversations_turn(&[item(3, "p", "talking"), waits(4, "queued", now - 600)], 3, now));
    // A wait older than half an hour was given up.
    assert!(conversations_turn(&[waits(1, "talking", now - 3600), item(3, "p", "talking")], 3, now));
}

#[test]
fn an_agent_is_restarted_at_most_once_a_minute() {
    let mut restarted = HashMap::new();
    let start = Instant::now();
    assert!(restart_due(&mut restarted, 7, start));
    assert_eq!(restarted.get(&7), Some(&start));
    let just_before = start + RESTART_AGAIN - std::time::Duration::from_millis(1);
    assert!(!restart_due(&mut restarted, 7, just_before));
    assert_eq!(restarted.get(&7), Some(&start));
    assert!(restart_due(&mut restarted, 8, just_before));
    let a_minute_on = start + RESTART_AGAIN;
    assert!(restart_due(&mut restarted, 7, a_minute_on));
    assert_eq!(restarted.get(&7), Some(&a_minute_on));
}

#[test]
fn a_transcript_that_ends_on_a_full_disk_is_picked() {
    let dir = std::env::temp_dir().join(format!("harness-disk-stopped-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (full, fine) = (dir.join("full.jsonl"), dir.join("fine.jsonl"));
    let filler = "{\"type\":\"assistant\",\"text\":\"working\"}\n".repeat(500);
    std::fs::write(&full, format!("{filler}{{\"type\":\"user\",\"content\":\"Error: ENOSPC: No space left on device, write\"}}\n")).unwrap();
    std::fs::write(&fine, format!("{{\"content\":\"No space left on device\"}}\n{filler}")).unwrap();
    assert!(disk_stopped(&full));
    assert!(!disk_stopped(&fine), "only the end of the transcript counts");
    assert!(!disk_stopped(&dir.join("gone.jsonl")));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn only_finished_items_whose_slot_in_the_pool_is_gone_lose_it() {
    let root = std::env::temp_dir().join(format!("harness-removed-slots-{}", std::process::id()));
    let kept = root.join("agent-1");
    std::fs::create_dir_all(&kept).unwrap();
    let gone = root.join("agent-2").to_string_lossy().into_owned();
    let at = |id, state: &str, w: &str| QueueItem { worktree: Some(w.into()), ..item(id, "p", state) };
    let items = [
        at(1, "done", &gone),
        at(2, "failed", &gone),
        at(3, "queued", &gone),
        at(4, "working", &gone),
        at(5, "checks", &gone),
        at(6, "talking", &gone),
        at(7, "done", &kept.to_string_lossy()),
        at(8, "done", "/nowhere/agent-2"),
        at(9, "done", "/nowhere/main-checkout"),
        item(10, "p", "done"),
    ];
    assert_eq!(removed_slot_holders(&items), vec![1, 2, 8]);
    let _ = std::fs::remove_dir_all(&root);
}

fn overnight(id: i64, project: &str, state: &str) -> QueueItem {
    QueueItem { overnight: true, ..item(id, project, state) }
}

#[test]
fn an_overnight_item_does_not_block_the_item_below_it() {
    let projects = vec!["a".to_string(), "b".to_string()];
    let items = vec![overnight(1, "a", "queued"), item(2, "a", "queued")];
    assert_eq!(to_start(&projects, &items, &|_| usize::MAX, 4, true, &|_| Vec::new()), (vec![2], Some(("a".into(), 1))));
    // Nor does it hold a lower project.
    let lower = vec![overnight(1, "a", "queued"), item(2, "b", "queued")];
    assert_eq!(to_start(&projects, &lower, &|_| usize::MAX, 4, true, &|_| Vec::new()), (vec![2], Some(("b".into(), 1))));
}

#[test]
fn an_overnight_item_waits_while_another_item_is_queued_or_working() {
    let projects = vec!["a".to_string(), "b".to_string()];
    let queued = vec![overnight(1, "a", "queued"), item(2, "b", "queued")];
    assert!(!to_start(&projects, &queued, &|_| usize::MAX, 4, true, &|_| Vec::new()).0.contains(&1));
    let working = vec![overnight(1, "a", "queued"), item(2, "b", "working")];
    assert_eq!(to_start(&projects, &working, &|_| usize::MAX, 4, true, &|_| Vec::new()), (vec![], Some(("b".into(), 1))));
    let triaging = vec![overnight(1, "a", "queued"), item(2, "b", "triaging")];
    assert_eq!(to_start(&projects, &triaging, &|_| usize::MAX, 4, true, &|_| Vec::new()).0, Vec::<i64>::new());
}

#[test]
fn an_overnight_item_starts_at_night_once_the_queues_are_empty() {
    let projects = vec!["a".to_string(), "b".to_string()];
    let items = vec![item(1, "a", "proposed"), overnight(2, "b", "queued"), overnight(3, "b", "queued")];
    assert_eq!(to_start(&projects, &items, &|_| usize::MAX, 4, true, &|_| Vec::new()), (vec![2], None));
    assert_eq!(to_start(&projects, &items, &|_| usize::MAX, 4, false, &|_| Vec::new()), (vec![], None));
    // A running overnight item does not stop the next one.
    let next = vec![overnight(2, "b", "working"), overnight(3, "b", "queued")];
    assert_eq!(to_start(&projects, &next, &|_| usize::MAX, 4, true, &|_| Vec::new()), (vec![3], None));
    assert_eq!(to_start(&projects, &next, &|_| usize::MAX, 1, true, &|_| Vec::new()), (vec![], None));
}

#[test]
fn finishing_items_go_below_the_front_run_and_above_the_rest() {
    assert_eq!(front_position(&[]), 1);
    assert_eq!(front_position(&[(1, false), (2, false)]), 1);
    assert_eq!(front_position(&[(1, true), (2, true), (3, false)]), 3);
    assert_eq!(front_position(&[(1, true), (2, true)]), 3);
    // One dragged down the queue is not part of the front run.
    assert_eq!(front_position(&[(1, true), (2, false), (3, true)]), 2);
}

fn merged(number: i64, branch: &str) -> db::MergedPr {
    db::MergedPr { number, title: format!("Title {number}"), branch: branch.to_string(), note: String::new(), into_branch: None, worktree: None, waits_for_user: false }
}

fn conflicting(number: i64, branch: &str) -> db::MergedPr {
    db::MergedPr { note: "main".into(), ..merged(number, branch) }
}

#[test]
fn one_conflict_item_takes_new_conflicts_per_repository() {
    let conflict_item = |id, kind: &str, state, folder: &str, pane: Option<&str>| QueueItem {
        kind: Some(kind.into()),
        pr_folder: Some(folder.into()),
        worker_pane: pane.map(Into::into),
        merged_prs: vec![conflicting(id, "b")],
        ..item(id, "a", state)
    };
    let items = vec![
        conflict_item(1, "conflict", "queued", "/r", None),
        conflict_item(2, "merged", "working", "/r", Some("%2")),
        conflict_item(3, "conflict", "working", "/other", Some("%3")),
        conflict_item(4, "conflict", "checks", "/r", None),
        conflict_item(5, "conflict", "working", "/r", Some("%5")),
    ];
    // The running one first, else the queued one; old merged items and items with no worker that finished never.
    assert_eq!(open_conflict(&items, "/r").map(|i| i.id), Some(5));
    assert_eq!(open_conflict(&items[..4], "/r").map(|i| i.id), Some(1));
    assert_eq!(open_conflict(&items[1..4], "/r").map(|i| i.id), None);
    // A queued item with a worker pane is one whose worker is starting: neither path takes it.
    assert_eq!(open_conflict(&[conflict_item(6, "conflict", "queued", "/r", Some("%6"))], "/r").map(|i| i.id), None);
    // One with no pull requests is not a repository's conflict item.
    assert_eq!(open_conflict(&[QueueItem { merged_prs: Vec::new(), ..conflict_item(7, "conflict", "working", "/r", Some("%7")) }], "/r").map(|i| i.id), None);
}

/// An in-memory database with a conflict item for pull request #1 (branch `b1`) in `/r`, in state `state`, with
/// worker pane `pane`; returns it, the item's id and the project's items.
fn conflict_db(state: &str, pane: Option<&str>) -> (rusqlite::Connection, i64, Vec<QueueItem>) {
    let (c, p) = projects_db(&["A"]);
    let first = conflicting(1, "b1");
    let description = prs_description(std::slice::from_ref(&first));
    let n = db::NewFinishing { project: &p[0], position: 1, kind: "conflict", text: CONFLICT_TITLE, description: &description, model: "opus", branch: Some("b1"), worktree: None, number: 1, folder: "/r", triager: None, merged: Some(&first) };
    let id = db::add_finishing_item(&c, &n).unwrap();
    c.execute("UPDATE queue_items SET state = ?2, worker_pane = ?3 WHERE id = ?1", rusqlite::params![id, state, pane]).unwrap();
    let items = db::queue_items(&c, &p[0]).unwrap();
    (c, id, items)
}

#[test]
fn a_new_conflict_joins_the_item_whose_agent_is_running_and_the_agent_is_told() {
    let (c, id, items) = conflict_db("working", Some("%1"));
    let joining = db::MergedPr { worktree: Some("/w2".into()), ..conflicting(2, "b2") };
    let (joined, brief) = join_conflict(&c, &items, "/r", &joining).unwrap().expect("joins the running item");
    assert_eq!(joined, id);
    let item = db::queue_item(&c, id).unwrap();
    assert_eq!(item.merged_prs.iter().map(|p| p.number).collect::<Vec<_>>(), [1, 2]);
    assert_eq!((item.text.as_str(), item.description.as_deref()), (CONFLICT_TITLE, Some("Pull requests #1, #2: Title 1; Title 2")));
    assert_eq!(item.state, "working");
    assert!(brief.contains("- #1 (Title 1)") && brief.contains("- #2 (Title 2): branch `b2`, base branch `main`, in its own working tree `/w2`"), "{brief}");
    let told = db::pending_messages(&c).unwrap();
    assert_eq!(told.len(), 1);
    assert_eq!((told[0].item_id, told[0].harness), (id, true));
    for part in ["#2", "Title 2", "`b2`", "`main`", "`/w2`"] {
        assert!(told[0].text.contains(part), "{part} missing from {}", told[0].text);
    }
}

#[test]
fn a_conflict_item_whose_worker_reported_done_goes_back_to_work_when_a_pull_request_joins() {
    for state in ["checks", "review"] {
        let (c, id, items) = conflict_db(state, Some("%1"));
        assert!(join_conflict(&c, &items, "/r", &conflicting(2, "b2")).unwrap().is_some(), "{state}");
        assert_eq!(db::queue_item(&c, id).unwrap().state, "working", "{state}");
        // With no tree of its own, the agent checks its branch out in its own working tree.
        assert!(db::pending_messages(&c).unwrap()[0].text.contains("git checkout --detach origin/b2"), "{state}");
    }
}

#[test]
fn the_joined_message_leaves_out_a_base_branch_it_does_not_know_and_names_the_item_s_pull_request() {
    let (c, _, items) = conflict_db("working", Some("%1"));
    join_conflict(&c, &items, "/r", &db::MergedPr { note: String::new(), ..conflicting(2, "b2") }).unwrap();
    let text = &db::pending_messages(&c).unwrap()[0].text;
    assert!(!text.contains("base branch `") && text.contains("branch `b2`, with no working tree") && text.contains("`done` and #1"), "{text}");
}

#[test]
fn a_conflict_joins_the_running_item_before_a_queued_one() {
    let (c, running, _) = conflict_db("working", Some("%1"));
    let p = db::queue_item(&c, running).unwrap().project_id;
    let queued = db::NewFinishing { project: &p, position: 1, kind: "conflict", text: "t", description: "t", model: "opus", branch: Some("b3"), worktree: None, number: 3, folder: "/r", triager: None, merged: Some(&conflicting(3, "b3")) };
    let queued = db::add_finishing_item(&c, &queued).unwrap();
    let items = db::queue_items(&c, &p).unwrap();
    assert_eq!(join_conflict(&c, &items, "/r", &conflicting(2, "b2")).unwrap().map(|j| j.0), Some(running));
    assert_eq!(db::queue_item(&c, queued).unwrap().merged_prs.len(), 1);
}

#[test]
fn a_conflict_joins_a_queued_item_without_telling_anyone() {
    let (c, id, items) = conflict_db("queued", None);
    assert_eq!(join_conflict(&c, &items, "/r", &conflicting(2, "b2")).unwrap().map(|j| j.0), Some(id));
    assert_eq!(db::queue_item(&c, id).unwrap().merged_prs.len(), 2);
    assert!(db::pending_messages(&c).unwrap().is_empty());
}

#[test]
fn a_conflict_gets_its_own_item_when_the_repository_s_item_cannot_act() {
    // Finished, waiting on its checks with its worker closed, or stopped: a new item is added.
    for (state, pane) in [("checks", None), ("review", None), ("archived", None), ("stopped", None), ("triaging", Some("%1"))] {
        let (c, id, items) = conflict_db(state, pane);
        assert_eq!(join_conflict(&c, &items, "/r", &conflicting(2, "b2")).unwrap(), None, "{state}");
        assert_eq!(db::queue_item(&c, id).unwrap().merged_prs.len(), 1, "{state}");
    }
}

#[test]
fn a_conflict_gets_its_own_item_when_the_running_worker_closed_in_between() {
    let (c, id, items) = conflict_db("working", Some("%1"));
    c.execute("UPDATE queue_items SET worker_pane = NULL, state = 'review' WHERE id = ?1", [id]).unwrap();
    assert_eq!(join_conflict(&c, &items, "/r", &conflicting(2, "b2")).unwrap(), None);
    assert!(db::pending_messages(&c).unwrap().is_empty());
}

#[test]
fn a_combined_conflict_item_names_each_pull_request() {
    let prs = [conflicting(328, "fix-a"), db::MergedPr { note: "fix-a".into(), ..conflicting(329, "feat-b") }];
    let brief = conflict_brief(&prs);
    assert!(brief.contains("- #328 (Title 328): branch `fix-a`, base branch `main`, in your working tree"));
    assert!(brief.contains("- #329 (Title 329): branch `feat-b`, base branch `fix-a`, in your working tree"));
    assert!(brief.contains("`origin/fix-a` checked out") && brief.contains("report `done` with #328"));
    // One with a working tree of its own is resolved there; the shared tree has the first without one checked out.
    let own = [db::MergedPr { worktree: Some("/wt/wt-3".into()), ..prs[0].clone() }, prs[1].clone()];
    let brief = conflict_brief(&own);
    assert!(brief.contains("- #328 (Title 328): branch `fix-a`, base branch `main`, in its own working tree `/wt/wt-3`"));
    assert!(brief.contains("`origin/feat-b` checked out") && !brief.contains("`origin/fix-a` checked out"));
    let all = [own[0].clone(), db::MergedPr { worktree: Some("/wt/wt-4".into()), ..prs[1].clone() }];
    assert!(!conflict_brief(&all).contains("checked out, detached"));
    // The Resolve conflicts button sends no base branch when GitHub's list lacks it.
    let unknown = [prs[0].clone(), db::MergedPr { note: String::new(), ..prs[1].clone() }];
    assert!(conflict_brief(&unknown).contains("- #329 (Title 329): branch `feat-b`, in your working tree"));
    assert_eq!(CONFLICT_TITLE, "Resolve conflicts");
    assert_eq!(prs_description(&prs), "Pull requests #328, #329: Title 328; Title 329");
    assert_eq!(prs_description(&prs[..1]), "Pull request #328: Title 328");
    let combined = QueueItem { kind: Some("conflict".into()), pr_number: Some(328), pr_folder: Some("/repo".into()), merged_prs: prs.to_vec(), ..item(1, "p", "queued") };
    assert!(covers(&combined, "/repo", 329));
}

#[test]
fn a_pull_request_inside_a_combined_clean_up_counts_as_taken() {
    let combined = QueueItem {
        kind: Some("merged".into()),
        pr_number: Some(328),
        pr_folder: Some("/repo".into()),
        merged_prs: vec![merged(328, "a"), merged(329, "b")],
        ..item(1, "p", "queued")
    };
    assert!(covers(&combined, "/repo", 329));
    assert!(covers(&combined, "/repo", 328));
    assert!(!covers(&combined, "/repo", 330));
    assert!(!covers(&combined, "/other", 329));
}

#[test]
fn only_a_conflict_item_for_the_pull_request_takes_a_conflict() {
    let pr = |id: i64, kind: Option<&str>| QueueItem {
        kind: kind.map(Into::into),
        pr_number: Some(7),
        pr_folder: Some("/repo".into()),
        branch: Some("feat-a".into()),
        ..item(id, "p", "queued")
    };
    // The ticket that opened the pull request, on its branch, takes a checks fix but not a conflict.
    let ticket = [pr(1, None)];
    assert!(super::taken_by(&ticket, "conflict", "/repo", 7, "feat-a").is_none());
    assert_eq!(super::taken_by(&ticket, "checks", "/repo", 7, "feat-a").map(|i| i.id), Some(1));
    let both = [pr(1, None), pr(2, Some("conflict"))];
    assert_eq!(super::taken_by(&both, "conflict", "/repo", 7, "feat-a").map(|i| i.id), Some(2));
    assert!(super::taken_by(&both, "conflict", "/repo", 8, "feat-b").is_none());
    assert!(super::taken_by(&both, "change", "/repo", 7, "feat-a").is_none());
    let brief = super::conflict_brief(&[conflicting(7, "feat-a")]);
    assert!(brief.contains("## Approach\nResolve the conflicts in pull request #7.\n\nAfter you push") && brief.trim_end().ends_with("Then go on to the next."), "{brief}");
}

#[test]
fn a_conflict_item_takes_a_new_conflict_only_while_it_can_still_act_on_it() {
    // A combined conflict item that resolved #20 and #22 earlier.
    let conflict = |id: i64, state: &str, pane: Option<&str>| QueueItem {
        kind: Some("conflict".into()),
        pr_number: Some(20),
        pr_folder: Some("/repo".into()),
        merged_prs: vec![conflicting(20, "feat-a"), conflicting(22, "feat-b")],
        worker_pane: pane.map(Into::into),
        ..item(id, "p", state)
    };
    let taken = |items: &[QueueItem]| super::taken_by(items, "conflict", "/repo", 22, "feat-b").map(|i| i.id);
    // Idle on its checks, its worker gone: no agent is resolving anything.
    assert_eq!(taken(&[conflict(657, "checks", None)]), None);
    assert_eq!(taken(&[conflict(657, "review", None)]), None);
    // Its worker is still kept on the checks, and is told of new conflicts.
    assert_eq!(taken(&[conflict(657, "checks", Some("%5"))]), Some(657));
    assert_eq!(taken(&[conflict(657, "working", Some("%5"))]), Some(657));
    // Not started yet: it resolves them when it starts.
    for state in ["queued", "hold", "triaging"] {
        assert_eq!(taken(&[conflict(657, state, None)]), Some(657), "{state}");
    }
    // Finished: a new item is added.
    for state in ["failed", "work_failed", "stopped"] {
        assert_eq!(taken(&[conflict(657, state, None)]), None, "{state}");
    }
    // Once a new item is added beside the idle one, the new one owns the conflict.
    assert_eq!(taken(&[conflict(657, "checks", None), conflict(700, "queued", None)]), Some(700));
}

#[test]
fn ticks_the_one_box_that_matches_and_nothing_else() {
    let brief = "## Approach\n### Phase 1: base\n- [ ] Add the command\n- [ ] Add the command's tests\n  - [x] Done before\nText - [ ] not a box\n- [ x] not a box\n";
    assert_eq!(
        super::tick(brief, "Add the command").unwrap(),
        "## Approach\n### Phase 1: base\n- [x] Add the command\n- [ ] Add the command's tests\n  - [x] Done before\nText - [ ] not a box\n- [ x] not a box\n"
    );
    assert_eq!(super::tick(brief, " tests ").unwrap(), brief.replacen("- [ ] Add the command's", "- [x] Add the command's", 1));
    assert!(super::tick(brief, "Add the").unwrap_err().starts_with("2 unticked boxes match"));
    assert_eq!(super::tick(brief, "Missing").unwrap_err(), "No unticked box matches \"Missing\".");
    assert_eq!(super::tick(brief, "Done before").unwrap_err(), "The box \"Done before\" is ticked already.");
    assert!(super::tick(brief, "").is_err());
    // A file without a final newline keeps it that way.
    assert_eq!(super::tick("- [ ] one", "one").unwrap(), "- [x] one");
}

#[test]
fn a_change_goes_on_the_same_pull_request() {
    let same = super::change_brief(7, "Title", "feat-a", "Fix the label");
    assert!(same.contains("git push origin HEAD:feat-a") && same.contains("gh pr edit 7") && same.contains("Open no new pull request"));
    assert!(!same.contains("gh pr create"));
}

#[test]
fn reads_the_pull_request_number_from_a_done_report() {
    assert_eq!(report_prs("done\n#273\nChecked with cargo test."), [273]);
    assert_eq!(report_prs("done\nOpened #41, then #42."), [41, 42]);
    assert!(report_prs("done\nNo number here, # 5, [#207](https://harness.invalid/queue/207)").is_empty());
}

#[test]
fn a_pull_request_is_deklonk_work_when_its_table_is_all_green() {
    let table = |rows: &str| format!("Intro.\n\n## Before and after\n| Function | Branches | Coverage | CRAP |\n|---|---|---|---|\n| `f` (before) | 14 | 0% | 210.0 |\n{rows}\n## Next\n");
    assert!(deklonk_ready(&table("| `f` | 6 | 100% | 6.0 |\n| `g` | 9 | 100% | 9.0 |")));
    assert!(!deklonk_ready(&table("| `f` | 6 | 100% | 6.0 |\n| `g` | 9 | 99% | 9.0 |")));
    assert!(!deklonk_ready(&table("| `f` | 10 | 100% | 10.0 |")));
    assert!(!deklonk_ready(&table("")), "only a before row");
    assert!(!deklonk_ready("A pull request with no table.\n| a | b |\n|---|---|\n| 1 | 2 |"));
    // Columns found by name, in any order, with others between; arrows and before/after columns give the after value.
    assert!(deklonk_ready("| crap | Mutation | function | coverage | branches |\n|-|-|-|-|-|\n| 12 → 6 | 5/5 | `f` | 0% -> 100% | 6 |"));
    assert!(!deklonk_ready("| Function | Branches | Coverage | CRAP |\n|-|-|-|-|\n| `f` | 6 | 100% → 80% | 6 |"));
    assert!(deklonk_ready("| Function | Branches | Coverage before | Coverage after | CRAP before | CRAP after |\n|-|-|-|-|-|-|\n| `f` | 6 | 0% | 100% | 42 | 6 |"));
    assert!(!deklonk_ready("| Function | Branches | Coverage before | Coverage after | CRAP before | CRAP after |\n|-|-|-|-|-|-|\n| `f` | 6 | 100% | 100% | 6 | 12 |"));
}

#[test]
fn reads_the_pull_request_repository_from_a_link_in_the_report() {
    let report = "done\n#297\n- See [PR #12](https://github.com/A/b/pull/12) and [PR #297](https://github.com/AdeptMind/ai-agents/pull/297).";
    assert_eq!(report_repo(report, 297).as_deref(), Some("AdeptMind/ai-agents"));
    assert_eq!(report_repo(report, 29), None);
    assert_eq!(report_repo("done\n#297", 297), None);
}

#[test]
fn moves_on_only_when_the_model_cannot_be_used() {
    assert!(model_unavailable("The triager failed: You're out of usage credits. Switch to another model, or manage usage credits at https://claude.ai/settings/usage?from=cc_cli_limit_message, to continue."));
    assert!(model_unavailable("The triager stopped: [claude-code:unrecognized_model] {\"model\":\"fable\"}"));
    assert!(!model_unavailable("The triager failed: it returned no brief"));
    assert!(!model_unavailable("The triager stopped: it gave no answer"));
}

#[test]
fn a_heads_check_runs_count_once_all_have_finished() {
    let run = |a: &str, b: Option<&str>, c: &str| json!({ "started_at": a, "completed_at": b, "conclusion": c });
    let done = [run("2026-01-01T10:01:00Z", Some("2026-01-01T10:09:00Z"), "success"), run("2026-01-01T10:00:00Z", Some("2026-01-01T10:05:00Z"), "failure")];
    assert_eq!(
        checks_run("h", &done),
        Some(json!({ "head": "h", "started": "2026-01-01T10:00:00Z", "finished": "2026-01-01T10:09:00Z", "passed": false }))
    );
    assert_eq!(checks_run("h", &[run("2026-01-01T10:00:00Z", None, "")]), None);
    assert_eq!(checks_run("h", &[]), None);
}


#[test]
fn conflict_event_is_added_only_when_the_conflict_changes() {
    use super::conflict_event;
    let conflicting = json!({"mergeable": "CONFLICTING"});
    let clean = json!({"mergeable": "MERGEABLE"});
    assert_eq!(conflict_event(&conflicting, None), Some("conflict"));
    assert_eq!(conflict_event(&conflicting, Some("conflict_cleared")), Some("conflict"));
    assert_eq!(conflict_event(&conflicting, Some("conflict")), None);
    assert_eq!(conflict_event(&clean, Some("conflict")), Some("conflict_cleared"));
    assert_eq!(conflict_event(&clean, Some("conflict_cleared")), None);
    assert_eq!(conflict_event(&clean, None), None);
    assert_eq!(conflict_event(&json!({}), Some("conflict")), Some("conflict_cleared"));
}

#[test]
fn changed_head_branch_is_a_nonempty_branch_other_than_the_items() {
    use super::changed_head_branch;
    let on = |b: Option<&str>| QueueItem { branch: b.map(Into::into), ..item(1, "p", "checks") };
    let pr = json!({"headRefName": "theirs"});
    assert_eq!(changed_head_branch(&pr, &on(Some("mine"))), Some("theirs"));
    assert_eq!(changed_head_branch(&pr, &on(None)), Some("theirs"));
    assert_eq!(changed_head_branch(&pr, &on(Some("theirs"))), None);
    assert_eq!(changed_head_branch(&json!({"headRefName": ""}), &on(Some("mine"))), None);
    assert_eq!(changed_head_branch(&json!({}), &on(Some("mine"))), None);
}

#[test]
fn only_a_deklonk_items_open_pull_request_merges_itself() {
    use super::merges_itself;
    let ready = json!({"state": "OPEN", "body": "| Function | Branches | Coverage | CRAP |\n|-|-|-|-|\n| `f` | 6 | 100% | 6.0 |"});
    let deklonk = QueueItem { kind: Some("deklonk".into()), ..item(1, "p", "checks") };
    assert!(merges_itself(&deklonk, &json!({"state": "OPEN"})));
    assert!(!merges_itself(&deklonk, &json!({"state": "MERGED"})));
    // A ticket's own pull request carries the table in Production, and waits for the user or the judge.
    assert!(!merges_itself(&item(1, "p", "checks"), &ready));
    // An item Harness added at night waits for the user even as a deklonk.
    assert!(!merges_itself(&QueueItem { no_automerge: true, ..deklonk }, &json!({"state": "OPEN"})));
}

#[test]
fn pr_outcome_archives_stops_reviews_waits_or_fails() {
    use super::{pr_outcome, PrOutcome::*};
    let pr = |state: &str| json!({"state": state, "headRefOid": "h2"});
    let checks = |state: &str| json!({"state": state});
    let told = |head: Option<&str>| QueueItem { checks_head: head.map(Into::into), ..item(1, "p", "checks") };
    let fresh = told(None);
    // Merged: archived; closed: stopped; whatever the checks.
    for c in ["passed", "none", "failed", "pending"] {
        assert_eq!(pr_outcome(&pr("MERGED"), &checks(c), &fresh), Archive, "{c}");
        assert_eq!(pr_outcome(&pr("CLOSED"), &checks(c), &fresh), Stop, "{c}");
    }
    // Open and passed (or no checks): in review, unless a draft or conflicting.
    for c in ["passed", "none"] {
        assert_eq!(pr_outcome(&pr("OPEN"), &checks(c), &fresh), Review);
        assert_eq!(pr_outcome(&json!({"state": "OPEN", "isDraft": true}), &checks(c), &fresh), Wait);
        assert_eq!(pr_outcome(&json!({"state": "OPEN", "mergeable": "CONFLICTING"}), &checks(c), &fresh), Wait);
    }
    // A conflict item is archived where another item would go to review; failed and running checks still count.
    let conflict = QueueItem { kind: Some("conflict".into()), checks_head: Some("h1".into()), ..item(1, "p", "checks") };
    for c in ["passed", "none"] {
        assert_eq!(pr_outcome(&pr("OPEN"), &checks(c), &conflict), Archive);
        assert_eq!(pr_outcome(&json!({"state": "OPEN", "isDraft": true}), &checks(c), &conflict), Wait);
    }
    assert_eq!(pr_outcome(&pr("OPEN"), &checks("failed"), &conflict), Failed);
    assert_eq!(pr_outcome(&pr("OPEN"), &checks("pending"), &conflict), Wait);
    // A checks item (it fixes failed checks) is archived the same way.
    let fix = QueueItem { kind: Some("checks".into()), ..item(1, "p", "working") };
    for c in ["passed", "none"] {
        assert_eq!(pr_outcome(&pr("OPEN"), &checks(c), &fix), Archive);
        assert_eq!(pr_outcome(&json!({"state": "OPEN", "isDraft": true}), &checks(c), &fix), Wait);
    }
    assert_eq!(pr_outcome(&pr("OPEN"), &checks("failed"), &fix), Failed);
    // Open and not passed: a failure on a head not yet told fails; anything else waits.
    assert_eq!(pr_outcome(&pr("OPEN"), &checks("pending"), &fresh), Wait);
    assert_eq!(pr_outcome(&pr("OPEN"), &json!({}), &fresh), Wait);
    assert_eq!(pr_outcome(&pr("OPEN"), &checks("failed"), &fresh), Failed);
    assert_eq!(pr_outcome(&pr("OPEN"), &checks("failed"), &told(Some("h1"))), Failed);
    assert_eq!(pr_outcome(&pr("OPEN"), &checks("failed"), &told(Some("h2"))), Wait);
    // No head in the view reads as an empty one.
    assert_eq!(pr_outcome(&json!({"state": "OPEN"}), &checks("failed"), &told(Some(""))), Wait);
    assert_eq!(pr_outcome(&json!({"state": "OPEN"}), &checks("failed"), &fresh), Failed);
}

#[test]
fn pr_checks_reads_the_rollup_on_the_head() {
    use super::pr_checks;
    let pr = |rollup: Value| json!({"headRefOid": "h", "statusCheckRollup": rollup});
    let run = |name: &str, conclusion: &str| json!({"name": name, "status": "COMPLETED", "conclusion": conclusion});
    assert_eq!(pr_checks(&pr(json!([run("a", "SUCCESS")])))["state"], "passed");
    assert_eq!(pr_checks(&pr(json!([run("a", "SUCCESS"), run("b", "FAILURE")])))["failing"], json!(["b"]));
    assert_eq!(pr_checks(&pr(json!([{"name": "a", "status": "IN_PROGRESS"}])))["state"], "pending");
    assert_eq!(pr_checks(&json!({"headRefOid": "pr-checks-new-head"}))["state"], "pending", "no checks yet on a new head");
}

#[test]
fn branch_base_slugs_the_name_then_the_description_then_the_text() {
    let base = |name: Option<&str>, description: Option<&str>, text: &str| {
        branch_base(&QueueItem { name: name.map(Into::into), description: description.map(Into::into), text: text.into(), ..item(1, "p", "queued") })
    };
    assert_eq!(base(Some("Fix the Bar"), Some("Ignored"), "ignored"), "fix-the-bar");
    assert_eq!(base(Some("  "), Some("Tidy up: Docs"), "ignored"), "tidy-up-docs");
    assert_eq!(base(None, Some(" "), "Plain text"), "plain-text");
    assert_eq!(base(None, None, "!!"), "project");
}

#[test]
fn branch_base_cuts_at_48_characters_and_drops_a_trailing_hyphen() {
    let base = |text: &str| branch_base(&QueueItem { text: text.into(), ..item(1, "p", "queued") });
    let exact = "a".repeat(48);
    assert_eq!(base(&exact), exact);
    assert_eq!(base(&"a".repeat(49)), exact);
    // Cut after 47 letters and a hyphen: the hyphen goes too.
    assert_eq!(base(&format!("{} b", "a".repeat(47))), "a".repeat(47));
    // Characters, not bytes: 49 two-byte letters cut to 48.
    assert_eq!(base(&"é".repeat(49)), "é".repeat(48));
}

#[test]
fn kept_worktree_prefers_the_legacy_tree_then_the_pull_requests_own() {
    let own = |b: &str, w: Option<&str>| db::MergedPr { worktree: w.map(Into::into), ..merged(1, b) };
    assert_eq!(kept_worktree(Some("/old".into()), &[own("a", Some("/wt-1"))]), Some("/old".into()));
    assert_eq!(kept_worktree(Some("/old".into()), &[]), Some("/old".into()));
    assert_eq!(kept_worktree(None, &[own("a", Some("/wt-1")), own("b", Some("/wt-2"))]), Some("/wt-1".into()));
    assert_eq!(kept_worktree(None, &[own("a", Some("/wt-1")), own("b", None)]), None);
    assert_eq!(kept_worktree(None, &[own("a", None), own("b", Some("/wt-2"))]), None);
    assert_eq!(kept_worktree(None, &[]), None);
}

#[test]
fn worker_prompt_for_a_new_item_says_where_it_works_then_the_brief() {
    let it = QueueItem { text: "  do the thing \n".into(), description: Some("Do it".into()), size: Some("small".into()), ..item(7, "p", "queued") };
    assert_eq!(
        worker_prompt(&it, "/main", "do-it", "/wt-1", Path::new("/r/7.md"), false, "\n## Files\n"),
        "🐴 Main checkout: /main\nItem number: 7\nBranch: do-it\nWorking tree: /wt-1\nReport file: /r/7.md\n\nThe brief:\n\nDescription: Do it\nSize: small\n\n## Files\n\nThe item as the user wrote it:\n\ndo the thing\n"
    );
}

#[test]
fn worker_prompt_with_no_description_or_size_leaves_them_empty() {
    assert_eq!(
        worker_prompt(&item(7, "p", "queued"), "/m", "b", "/w", Path::new("/r"), false, ""),
        "🐴 Main checkout: /m\nItem number: 7\nBranch: b\nWorking tree: /w\nReport file: /r\n\nThe brief:\n\nDescription: \nSize: \n\n\n\nThe item as the user wrote it:\n\n\n"
    );
}

#[test]
fn worker_prompt_adds_the_resume_note_the_open_pull_request_the_failure_and_the_images() {
    let it = QueueItem {
        kind: Some("checks".into()),
        pr_number: Some(12),
        pr_failure: Some("lint failed".into()),
        images: vec!["/a.png".into(), "/b.png".into()],
        ..item(7, "p", "queued")
    };
    let prompt = worker_prompt(&it, "/m", "fix-x", "/w", Path::new("/r"), true, "brief");
    let head = "🐴 Main checkout: /m\nItem number: 7\nBranch: fix-x\nWorking tree: /w\nReport file: /r\n";
    let resume = "\nAn earlier worker on this item left the working tree; continue its work there.\n";
    let pr = "\nThis item works on open pull request #12. Commit on top of `origin/fix-x` and push with `git push origin HEAD:fix-x`. Make no other branch and open no new pull request; report `done` with #12.\n";
    let failed = "\nThis item's pull request is open, and its checks failed after the last worker stopped. lint failed\nOnce pushed, report `done` with the number again.\n";
    let brief = "\nThe brief:\n\nDescription: \nSize: \n\nbrief\n\nThe item as the user wrote it:\n\n\n";
    let images = "\nImages that come with it; Read each one:\n- /a.png\n- /b.png\n";
    assert_eq!(prompt, format!("{head}{resume}{pr}{failed}{brief}{images}"));
}

#[test]
fn worker_prompt_names_the_open_pull_request_only_for_its_kinds_with_a_number() {
    let names_pr = |kind: Option<&str>, pr: Option<i64>| {
        worker_prompt(&QueueItem { kind: kind.map(Into::into), pr_number: pr, ..item(7, "p", "queued") }, "/m", "b", "/w", Path::new("/r"), false, "").contains("open pull request #")
    };
    assert!(names_pr(Some("checks"), Some(3)));
    assert!(names_pr(Some("conflict"), Some(3)));
    assert!(names_pr(Some("change"), Some(3)));
    assert!(!names_pr(Some("merged"), Some(3)));
    assert!(!names_pr(None, Some(3)));
    assert!(!names_pr(Some("checks"), None));
}

#[test]
fn command_tail_reads_the_prompt_file_then_adds_each_working_tree_once() {
    let own = |b: &str, w: Option<&str>| db::MergedPr { worktree: w.map(Into::into), ..merged(1, b) };
    assert_eq!(command_tail(None, "/wt-1", &[]), " --add-dir '/wt-1'");
    assert_eq!(command_tail(Some(Path::new("/p/it's.md")), "/wt-1", &[]), r#" "$(cat '/p/it'\''s.md' && rm '/p/it'\''s.md')" --add-dir '/wt-1'"#);
    assert_eq!(
        command_tail(None, "/wt-1", &[own("a", Some("/wt-1")), own("b", None), own("c", Some("/wt-3")), own("d", Some("/wt-4"))]),
        " --add-dir '/wt-1' '/wt-3' '/wt-4'"
    );
}

/// What `list_all` gives a worker: why it is blocked, from its question, its stop record and whether it can be moved.
fn blocked(asking: bool, stop: Option<&str>, on_auto: bool, limited: bool, next_limited: bool) -> Option<String> {
    super::sessions::blocked_reason(asking, stop, moves_off_limit(on_auto, limited, next_limited), false)
}

#[test]
fn a_worker_whose_turn_ended_without_a_report_is_blocked() {
    let reason = |asking, stop, stopped| super::sessions::blocked_reason(asking, stop, false, stopped);
    assert_eq!(reason(false, None, true).as_deref(), Some("Stopped without a report"));
    assert_eq!(reason(false, None, false), None);
    // A question or a failed turn says more about why it stopped.
    assert_eq!(reason(true, None, true).as_deref(), Some("Waiting for your answer"));
    assert_eq!(reason(false, Some("server_error"), true).as_deref(), Some("Stopped by an error (server error)"));
    // A worker Harness can move off its usage limit is not blocked by the limit, but it still stopped without a report.
    assert_eq!(super::sessions::blocked_reason(false, Some("rate_limit"), true, true), None);
}

#[test]
fn a_worker_waiting_on_its_background_task_has_not_stopped() {
    let ended = || true;
    assert!(has_stopped(false, false, false, ended));
    // Its turn ended, but a background task it started is still running: it goes on when the task ends.
    assert!(!has_stopped(true, false, false, ended));
    assert!(!has_stopped(false, true, false, ended), "a question says more");
    assert!(!has_stopped(false, false, true, ended), "it reported");
    assert!(!has_stopped(false, false, false, || false), "its turn goes on");
    // The turn's end is read only when nothing else settles it.
    assert!(!has_stopped(true, false, false, || unreachable!()));
}

#[test]
fn a_turns_end_counts_until_its_transcript_goes_on() {
    let dir = std::env::temp_dir().join(format!("harness-end-{}", uuid::Uuid::new_v4()));
    let (usage, records) = (dir.join("usage"), dir.join("records"));
    std::fs::create_dir_all(usage.join("ends")).unwrap();
    std::fs::create_dir_all(&records).unwrap();
    let id = "0f6c2b1e-0000-4000-8000-000000000002";
    let line = |kind: &str, time: &str| json!({"type": kind, "timestamp": time, "message": {"model": "claude-opus", "content": "x"}}).to_string() + "\n";
    // No record: the turn has not ended.
    assert!(!crate::usage::turn_ended(&usage, &records, id));
    // 2026-01-01T00:00:00Z is 1767225600.
    let transcript = line("user", "2026-01-01T00:00:00Z") + &line("assistant", "2026-01-01T00:00:10Z");
    std::fs::write(records.join(format!("{id}.jsonl")), &transcript).unwrap();
    std::fs::write(usage.join("ends").join(id), "1767225611.5").unwrap();
    assert!(crate::usage::turn_ended(&usage, &records, id));
    assert!(crate::usage::turn_ended(&usage, &records, id), "reading the record keeps it");
    // The next prompt is written after the turn's end: the record is forgotten.
    std::fs::write(records.join(format!("{id}.jsonl")), transcript + &line("user", "2026-01-01T00:01:00Z")).unwrap();
    assert!(!crate::usage::turn_ended(&usage, &records, id));
    assert!(!usage.join("ends").join(id).exists());
    // A restart on another account forgets it too.
    std::fs::write(usage.join("ends").join(id), "1767225700").unwrap();
    crate::usage::clear_stop(&usage, id);
    assert!(!usage.join("ends").join(id).exists());
    // A name that is not a session id is never read.
    assert!(!crate::usage::turn_ended(&usage, &records, "../x"));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_turn_that_answers_the_user_is_not_a_stop() {
    let dir = std::env::temp_dir().join(format!("harness-reply-{}", uuid::Uuid::new_v4()));
    let (usage, records) = (dir.join("usage"), dir.join("records"));
    std::fs::create_dir_all(usage.join("ends")).unwrap();
    std::fs::create_dir_all(&records).unwrap();
    let id = "0f6c2b1e-0000-4000-8000-000000000003";
    let prompt = |text: &str, time: &str| json!({"type": "user", "timestamp": time, "message": {"content": text}}).to_string() + "\n";
    let reply = |time: &str| json!({"type": "assistant", "timestamp": time, "message": {"model": "claude-opus", "content": [{"type": "text", "text": "Done."}]}}).to_string() + "\n";
    let brief = prompt("\u{1f434} Item number: 1", "2026-01-01T00:00:00Z") + &reply("2026-01-01T00:00:10Z");
    let ended = |transcript: &str| {
        std::fs::write(records.join(format!("{id}.jsonl")), transcript).unwrap();
        std::fs::write(usage.join("ends").join(id), "1767225700").unwrap();
        turn_stopped(&usage, &records, id)
    };
    assert!(ended(&brief), "its turn on the brief ended with no report");
    let user = brief.clone() + &prompt("shut down colima", "2026-01-01T00:01:00Z") + &reply("2026-01-01T00:01:10Z");
    assert!(!ended(&user), "it answered the user's message");
    let nudge = user + &prompt("\u{1f434} Checks failed.", "2026-01-01T00:01:20Z") + &reply("2026-01-01T00:01:30Z");
    assert!(ended(&nudge), "its turn on Harness's message ended with no report");
    std::fs::remove_file(usage.join("ends").join(id)).unwrap();
    assert!(!turn_stopped(&usage, &records, id), "its turn has not ended");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_worker_asking_a_question_is_blocked() {
    assert_eq!(blocked(true, None, true, false, false).as_deref(), Some("Waiting for your answer"));
    assert_eq!(blocked(false, None, true, false, false), None);
}

#[test]
fn a_worker_stopped_by_a_failed_turn_is_blocked_until_its_transcript_goes_on() {
    let dir = std::env::temp_dir().join(format!("harness-stop-{}", uuid::Uuid::new_v4()));
    let (usage, records) = (dir.join("usage"), dir.join("records"));
    std::fs::create_dir_all(usage.join("stops")).unwrap();
    std::fs::create_dir_all(&records).unwrap();
    let id = "0f6c2b1e-0000-4000-8000-000000000001";
    let line = |kind: &str, model: &str, time: &str| json!({"type": kind, "timestamp": time, "message": {"model": model, "content": "x"}}).to_string() + "\n";
    // 2026-01-01T00:00:00Z is 1767225600.
    let transcript = line("user", "", "2026-01-01T00:00:00Z") + &line("assistant", "<synthetic>", "2026-01-01T00:00:10Z");
    std::fs::write(records.join(format!("{id}.jsonl")), &transcript).unwrap();
    std::fs::write(usage.join("stops").join(id), "1767225605.5 server_error").unwrap();
    let stop = crate::usage::stop_failure(&usage, &records, id);
    assert_eq!(stop.as_deref(), Some("server_error"));
    assert_eq!(blocked(false, stop.as_deref(), true, false, false).as_deref(), Some("Stopped by an error (server error)"));
    // The user's next prompt is written after the failure: the record is forgotten.
    std::fs::write(records.join(format!("{id}.jsonl")), transcript + &line("user", "", "2026-01-01T00:01:00Z")).unwrap();
    assert_eq!(crate::usage::stop_failure(&usage, &records, id), None);
    assert!(!usage.join("stops").join(id).exists());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_usage_limit_stop_on_automatic_with_another_account_free_is_not_blocked() {
    assert_eq!(blocked(false, Some("rate_limit"), true, true, false), None);
}

#[test]
fn a_usage_limit_stop_is_blocked_once_no_account_is_free_or_the_project_is_not_on_automatic() {
    let stuck = Some("Stopped at its usage limit");
    // Every account at its limit.
    assert_eq!(blocked(false, Some("rate_limit"), true, true, true).as_deref(), stuck);
    // Not on Automatic, though another account is free.
    assert_eq!(blocked(false, Some("rate_limit"), false, true, false).as_deref(), stuck);
    // Its account's limit has reset, so Harness does not move it, but it stays stopped.
    assert_eq!(blocked(false, Some("rate_limit"), true, false, false).as_deref(), stuck);
}

#[test]
fn conversation_rules_add_the_tools_then_the_cleanup_section_after_the_base_rules() {
    let harness = crate::prompts::harness();
    let base = crate::prompts::fill(crate::prompts::text(include_str!("../../../prompts/conversation.md")), &[("harness", &harness), ("exe", &crate::prompts::exe()), ("id", "42")]);
    let tools = crate::prompts::fill(crate::prompts::text(include_str!("../../../prompts/conversation-harness.md")), &[("project", "p1")]);
    let cleanup = crate::prompts::fill(crate::prompts::text(include_str!("../../../prompts/conversation-cleanup.md")), &[("harness", &harness)]);
    assert!(base.contains(&format!("`{harness} queue add <file>`")), "{base}");
    assert_eq!(conversation_rules(42, false, false, "p1"), base);
    assert_eq!(conversation_rules(42, false, true, "p1"), format!("{base}\n\n{tools}"));
    assert_eq!(conversation_rules(42, true, false, "p1"), format!("{base}\n\n{cleanup}"));
    assert_eq!(conversation_rules(42, true, true, "p1"), format!("{base}\n\n{tools}\n\n{cleanup}"));
    assert!(conversation_rules(42, false, true, "p2").contains("has the id p2;"));
}

#[test]
fn conversation_rules_give_the_message_command_with_the_conversations_number() {
    let rules = conversation_rules(42, false, false, "p1");
    assert!(rules.contains(&format!("`{} message 42 \"<text>\"`", crate::prompts::harness())), "{rules}");
    assert!(rules.contains(&format!("<string>{}</string>", crate::prompts::exe())), "{rules}");
    assert!(rules.contains("<key>StartCalendarInterval</key>"), "{rules}");
    assert!(!rules.contains("{{"), "{rules}");
}

#[test]
fn a_message_goes_to_a_running_conversation_whose_agent_is_live() {
    let live: HashSet<String> = ["%3".to_string()].into();
    let talk = QueueItem { worker_pane: Some("%3".into()), ..item(1, "p", "talking") };
    assert_eq!(delivery(Some(&talk), &live, false, false), Delivery::Post("%3"));
    assert_eq!(delivery(Some(&talk), &live, false, true), Delivery::Post("%3"));
}

#[test]
fn a_harness_message_goes_to_a_running_worker_whose_agent_is_live() {
    let live: HashSet<String> = ["%3".to_string()].into();
    for state in ["working", "checks"] {
        let worker = QueueItem { worker_pane: Some("%3".into()), ..item(1, "p", state) };
        assert_eq!(delivery(Some(&worker), &live, false, true), Delivery::Post("%3"), "{state}");
    }
}

#[test]
fn a_message_waits_while_the_agent_starts_switches_or_is_not_live() {
    let live: HashSet<String> = ["%3".to_string()].into();
    let on = |state: &str, pane: Option<&str>| QueueItem { worker_pane: pane.map(Into::into), ..item(1, "p", state) };
    assert_eq!(delivery(Some(&on("talking", Some("%3"))), &live, true, false), Delivery::Wait);
    assert_eq!(delivery(Some(&on("talking", Some("json:queue-talk-1"))), &live, false, false), Delivery::Wait);
    assert_eq!(delivery(Some(&on("talking", None)), &live, false, false), Delivery::Wait);
    assert_eq!(delivery(Some(&on("working", Some("%3"))), &live, true, true), Delivery::Wait);
    assert_eq!(delivery(Some(&on("working", Some("%9"))), &live, false, true), Delivery::Wait);
}

#[test]
fn a_message_for_a_missing_ended_or_other_item_is_dropped() {
    let live: HashSet<String> = ["%3".to_string()].into();
    let ended = QueueItem { worker_pane: Some("%3".into()), archived_at: Some("now".into()), ..item(1, "p", "talking") };
    let worker = QueueItem { worker_pane: Some("%3".into()), ..item(2, "p", "working") };
    let review = QueueItem { worker_pane: Some("%3".into()), ..item(3, "p", "review") };
    assert_eq!(delivery(None, &live, false, true), Delivery::Drop);
    assert_eq!(delivery(Some(&ended), &live, false, true), Delivery::Drop);
    assert_eq!(delivery(Some(&review), &live, false, true), Delivery::Drop);
    // `harness message` is for conversations alone.
    assert_eq!(delivery(Some(&worker), &live, false, false), Delivery::Drop);
    // A worker whose pane is gone has ended.
    assert_eq!(delivery(Some(&QueueItem { worker_pane: None, ..worker }), &live, false, true), Delivery::Drop);
}

#[test]
fn conversations_and_unended_workers_run_agents() {
    for (state, runs) in [("talking", true), ("working", true), ("checks", true), ("review", false), ("queued", false), ("done", false)] {
        assert_eq!(runs_agent(&item(1, "p", state)), runs, "{state}");
    }
    assert!(!runs_agent(&QueueItem { archived_at: Some("now".into()), ..item(1, "p", "talking") }));
}

/// A database with a project and, in order: a conversation and two workers (one waiting on checks) whose agents run, a
/// conversation with no pane yet, a queued item, and an ended conversation. Returns it and the running items' ids.
fn announce_db() -> (rusqlite::Connection, Vec<i64>) {
    let (c, projects) = projects_db(&["p"]);
    let p = &projects[0];
    let add = |state: &str, pane: Option<&str>| {
        let id = db::add_conversation(&c, p, "text", &[], "").unwrap().id;
        c.execute("UPDATE queue_items SET state = ?2, worker_pane = ?3 WHERE id = ?1", rusqlite::params![id, state, pane]).unwrap();
        id
    };
    let running = vec![add("talking", Some("%1")), add("working", Some("%2")), add("checks", Some("json:queue-3"))];
    add("talking", None);
    add("queued", None);
    let ended = add("talking", Some("%4"));
    db::archive_queue_item(&c, ended, false).unwrap();
    (c, running)
}

/// The names `HARNESS_COMMANDS` gives, but for `left_out`.
fn names_but(left_out: &str) -> Vec<&'static str> {
    crate::HARNESS_COMMANDS.iter().map(|c| c.name).filter(|n| *n != left_out).collect()
}

fn all_names() -> Vec<String> {
    crate::HARNESS_COMMANDS.iter().map(|c| c.name.to_string()).collect()
}

#[test]
fn a_new_command_is_announced_once_to_every_running_agent() {
    let (c, running) = announce_db();
    crate::update::set_announced_commands(&c, &names_but("item tick")).unwrap();
    announce_commands(&c, crate::HARNESS_COMMANDS, "harness").unwrap();
    let messages = db::pending_messages(&c).unwrap();
    assert_eq!(messages.iter().map(|m| m.item_id).collect::<Vec<_>>(), running);
    for m in &messages {
        assert!(m.harness);
        assert!(m.text.contains("- `harness item tick <number> \"<box text>\"`: Tick the one box"), "{}", m.text);
        assert!(!m.text.contains("queue add"), "{}", m.text);
        assert!(!m.text.contains("{{"), "{}", m.text);
    }
    assert_eq!(crate::update::announced_commands(&c).unwrap(), Some(all_names()));
}

#[test]
fn a_second_run_announces_nothing() {
    let (c, _) = announce_db();
    crate::update::set_announced_commands(&c, &names_but("item tick")).unwrap();
    announce_commands(&c, crate::HARNESS_COMMANDS, "harness").unwrap();
    let first = db::pending_messages(&c).unwrap().len();
    announce_commands(&c, crate::HARNESS_COMMANDS, "harness").unwrap();
    assert_eq!(db::pending_messages(&c).unwrap().len(), first);
}

#[test]
fn a_first_run_only_records_the_commands() {
    let (c, _) = announce_db();
    assert_eq!(crate::update::announced_commands(&c).unwrap(), None);
    announce_commands(&c, crate::HARNESS_COMMANDS, "harness").unwrap();
    assert_eq!(db::pending_messages(&c).unwrap(), []);
    assert_eq!(crate::update::announced_commands(&c).unwrap(), Some(all_names()));
}

#[test]
fn a_command_a_downgrade_took_away_is_dropped_from_the_record_and_announced_again() {
    let (c, running) = announce_db();
    // The downgraded version had no `item tick`, but had a command this one has not.
    crate::update::set_announced_commands(&c, &[names_but("item tick"), vec!["gone"]].concat()).unwrap();
    announce_commands(&c, crate::HARNESS_COMMANDS, "harness").unwrap();
    assert_eq!(db::pending_messages(&c).unwrap().len(), running.len());
    assert_eq!(crate::update::announced_commands(&c).unwrap(), Some(all_names()));
}

#[test]
fn announcing_reports_a_database_it_cannot_read() {
    let c = rusqlite::Connection::open_in_memory().unwrap();
    assert!(announce_commands(&c, crate::HARNESS_COMMANDS, "harness").is_err());
}

/// An in-memory database with projects named `names`, in that order in the sidebar; returns it and their ids.
fn projects_db(names: &[&str]) -> (rusqlite::Connection, Vec<String>) {
    let c = db::open(":memory:").unwrap();
    // A new project goes first, so the last name is created first.
    let mut ids: Vec<String> = names.iter().rev().map(|n| db::create_project(&c, n).unwrap().id).collect();
    ids.reverse();
    (c, ids)
}

/// Adds an item in state `state` to project `project`'s queue.
fn add_item(c: &rusqlite::Connection, project: &str, state: &str) -> i64 {
    let id = db::add_queue_item(c, project, "work", &[], "s", false).unwrap().id;
    c.execute("UPDATE queue_items SET state = ?2 WHERE id = ?1", rusqlite::params![id, state]).unwrap();
    id
}

/// `project_ahead` for project `project`, with briefs that name no files.
fn ahead_of(c: &rusqlite::Connection, project: &str) -> Result<Option<Ahead>, String> {
    super::project_ahead(c, project, &|_| Vec::new())
}

/// A project waits for `name`, which has `n` items left.
fn waits(name: &str, n: usize) -> Result<Option<Ahead>, String> {
    Ok(Some(Ahead::Waits(name.to_string(), n)))
}

#[test]
fn a_project_none_of_whose_items_would_start_waits_for_the_first_project_above_it_with_items() {
    let (c, p) = projects_db(&["A", "B", "C"]);
    add_item(&c, &p[0], "queued");
    add_item(&c, &p[0], "triaging");
    add_item(&c, &p[0], "talking");
    add_item(&c, &p[1], "queued");
    add_item(&c, &p[2], "queued");
    // Two agents: A's queued item and B's take them, so C waits, for A, with its two items that hold.
    db::set_setting(&c, super::AGENTS_AT_ONCE, "2").unwrap();
    assert_eq!(ahead_of(&c, &p[2]), waits("A", 2));
    // With a third agent, C's item starts too: it waits for nothing.
    db::set_setting(&c, super::AGENTS_AT_ONCE, "3").unwrap();
    assert_eq!(ahead_of(&c, &p[2]), Ok(None));
}

#[test]
fn a_project_whose_items_would_start_or_with_none_above_it_waits_for_nothing() {
    let (c, p) = projects_db(&["A", "B", "C"]);
    db::set_setting(&c, super::AGENTS_AT_ONCE, "4").unwrap();
    add_item(&c, &p[0], "queued");
    add_item(&c, &p[1], "queued");
    assert_eq!(ahead_of(&c, &p[0]), Ok(None));
    assert_eq!(ahead_of(&c, &p[1]), Ok(None));
    // A's own held item stops it, and no project above has items.
    let (c, p) = projects_db(&["A"]);
    add_item(&c, &p[0], "hold");
    add_item(&c, &p[0], "queued");
    assert_eq!(ahead_of(&c, &p[0]), Ok(None));
}

#[test]
fn a_project_with_nothing_queued_or_a_worker_running_waits_for_nothing() {
    let (c, p) = projects_db(&["A", "B", "C"]);
    add_item(&c, &p[0], "queued");
    add_item(&c, &p[1], "review");
    add_item(&c, &p[2], "queued");
    add_item(&c, &p[2], "working");
    assert_eq!(ahead_of(&c, &p[1]), Ok(None));
    assert_eq!(ahead_of(&c, &p[2]), Ok(None));
}

#[test]
fn a_paused_project_waits_for_nothing_and_holds_no_project_below_it() {
    let (c, p) = projects_db(&["A", "B", "C", "D"]);
    db::set_setting(&c, super::AGENTS_AT_ONCE, "1").unwrap();
    add_item(&c, &p[0], "queued");
    add_item(&c, &p[1], "queued");
    add_item(&c, &p[3], "queued");
    super::set_paused(&c, &p[0], true).unwrap();
    assert_eq!(ahead_of(&c, &p[0]), Ok(None));
    // With A paused, B takes the one agent and D waits for B.
    assert_eq!(ahead_of(&c, &p[3]), waits("B", 1));
}

#[test]
fn an_archived_project_holds_no_project_below_it() {
    let (c, p) = projects_db(&["A", "B", "C", "D"]);
    db::set_setting(&c, super::AGENTS_AT_ONCE, "1").unwrap();
    add_item(&c, &p[0], "queued");
    add_item(&c, &p[3], "queued");
    assert_eq!(ahead_of(&c, &p[3]), waits("A", 1));
    db::archive_project(&c, &p[0]).unwrap();
    assert_eq!(ahead_of(&c, &p[3]), Ok(None));
}

#[test]
fn a_project_below_the_agent_work_line_is_below_it_and_holds_nothing() {
    let (c, p) = projects_db(&["A", "B", "C"]);
    db::set_setting(&c, super::AGENTS_AT_ONCE, "1").unwrap();
    add_item(&c, &p[0], "queued");
    add_item(&c, &p[2], "queued");
    db::reorder_projects(&c, &p, &[p[0].clone()]).unwrap();
    assert_eq!(ahead_of(&c, &p[0]), Ok(Some(Ahead::BelowLine)));
    // A below the line holds back nobody: C gets the agent.
    assert_eq!(ahead_of(&c, &p[2]), Ok(None));
    // Paused, it says only that it is paused.
    super::set_paused(&c, &p[0], true).unwrap();
    assert_eq!(ahead_of(&c, &p[0]), Ok(None));
}

#[test]
fn only_unpaused_projects_above_the_agent_work_line_get_agents() {
    let (c, p) = projects_db(&["A", "B", "C"]);
    let projects = |c: &rusqlite::Connection| db::list_projects(c, false).unwrap();
    // With no line saved, it sits at the bottom: every project gets agents.
    assert_eq!(agent_projects(&c, &projects(&c)).unwrap(), p);
    db::reorder_projects(&c, &p, &[p[2].clone()]).unwrap();
    super::set_paused(&c, &p[0], true).unwrap();
    assert_eq!(agent_projects(&c, &projects(&c)).unwrap(), vec![p[1].clone()]);
    assert_eq!(super::below_line(&c).unwrap(), vec![p[2].clone()]);
}

#[test]
fn a_project_below_the_line_never_gets_an_item_even_with_free_agents() {
    let (c, p) = projects_db(&["A", "B"]);
    let items = vec![item(1, &p[0], "queued"), item(2, &p[1], "queued")];
    db::reorder_projects(&c, &p, &[p[1].clone()]).unwrap();
    let ids = agent_projects(&c, &db::list_projects(&c, false).unwrap()).unwrap();
    assert_eq!(to_start(&ids, &items, &|_| usize::MAX, 8, false, &|_| Vec::new()).0, vec![1]);
    // Nor at night with an overnight item.
    let night = vec![overnight(3, &p[1], "queued")];
    assert_eq!(to_start(&ids, &night, &|_| usize::MAX, 8, true, &|_| Vec::new()).0, Vec::<i64>::new());
}

#[test]
fn a_paused_project_above_the_line_gets_no_item() {
    let (c, p) = projects_db(&["A", "B"]);
    let items = vec![item(1, &p[0], "queued"), item(2, &p[1], "queued")];
    super::set_paused(&c, &p[0], true).unwrap();
    let ids = agent_projects(&c, &db::list_projects(&c, false).unwrap()).unwrap();
    assert_eq!(to_start(&ids, &items, &|_| usize::MAX, 8, false, &|_| Vec::new()).0, vec![2]);
}

#[test]
fn saving_the_order_puts_the_projects_below_the_line_last() {
    let (c, p) = projects_db(&["A", "B", "C"]);
    // B is dragged below the line though the order names it second.
    db::reorder_projects(&c, &p, &[p[1].clone()]).unwrap();
    let order: Vec<String> = db::list_projects(&c, false).unwrap().into_iter().map(|x| x.id).collect();
    assert_eq!(order, vec![p[0].clone(), p[2].clone(), p[1].clone()]);
    // A new project goes first, above the line, and the line stays above B.
    let d = db::create_project(&c, "D").unwrap().id;
    assert_eq!(agent_projects(&c, &db::list_projects(&c, false).unwrap()).unwrap(), vec![d, p[0].clone(), p[2].clone()]);
}

#[test]
fn a_tree_is_taken_only_from_an_idle_worker_of_the_pool_the_longest_idle_first() {
    let root = Path::new("/home/harness-harness/worktrees");
    let slot = |n: i64| format!("/home/harness-harness/worktrees/wt-{n}");
    let mut idle = item(1, "p", "checks");
    idle.worktree = Some(slot(1));
    idle.updated_at = "2026-12-13T10:00:00.000Z".into();
    // Nothing waits, or only items at work: no tree to take.
    assert_eq!(idle_longest(&[idle.clone()], 1, root, &|_| false), None);
    let mut working = item(2, "p", "working");
    working.worktree = Some(slot(2));
    assert_eq!(idle_longest(&[working.clone()], 9, root, &|_| false), None);
    let mut review = item(3, "p", "review");
    review.worktree = Some(slot(3));
    review.updated_at = "2026-12-13T09:00:00.000Z".into();
    let mut no_tree = item(4, "p", "checks");
    no_tree.updated_at = "2026-12-13T08:00:00.000Z".into();
    let mut other_pool = item(5, "p", "checks");
    other_pool.worktree = Some("/home/harness-harness/conversation-worktrees/wtc-1".into());
    other_pool.updated_at = "2026-12-13T07:00:00.000Z".into();
    let mut not_slot = item(6, "p", "review");
    not_slot.worktree = Some("/home/harness-harness/worktrees/branch-tree".into());
    not_slot.updated_at = "2026-12-13T06:00:00.000Z".into();
    let items = [idle.clone(), working, review, no_tree, other_pool, not_slot];
    assert_eq!(idle_longest(&items, 9, root, &|_| false), Some((3, slot(3).as_str())));
    assert_eq!(idle_longest(&items, 3, root, &|_| false), Some((1, slot(1).as_str())));
}

#[test]
fn a_worker_without_a_session_or_a_tree_counts_as_mid_turn() {
    let claude = Path::new("/nowhere/.claude");
    let mut worker = item(1, "p", "checks");
    worker.worktree = Some("/home/harness-harness/worktrees/wt-1".into());
    assert!(worker_in_turn(claude, &worker));
    worker.worker_session_id = Some("s".into());
    // A session whose transcript cannot be read.
    assert!(worker_in_turn(claude, &worker));
    worker.worktree = None;
    assert!(worker_in_turn(claude, &worker));
}

#[test]
fn a_tree_is_not_taken_from_a_worker_whose_session_is_mid_turn() {
    let root = Path::new("/home/harness-harness/worktrees");
    let checks = |id: i64, at: &str| {
        let mut i = item(id, "p", "checks");
        i.worktree = Some(format!("/home/harness-harness/worktrees/wt-{id}"));
        i.updated_at = at.into();
        i
    };
    let items = [checks(1, "2026-12-13T09:00:00.000Z"), checks(2, "2026-12-13T10:00:00.000Z")];
    // The older worker is still in a turn (running a step between two commands): the newer idle one gives its tree.
    let older_busy: &dyn Fn(&QueueItem) -> bool = &|i| i.id == 1;
    assert_eq!(idle_longest(&items, 9, root, older_busy), Some((2, "/home/harness-harness/worktrees/wt-2")));
    assert_eq!(idle_longest(&items, 9, root, &|_| false), Some((1, "/home/harness-harness/worktrees/wt-1")));
    assert_eq!(idle_longest(&items, 9, root, &|_| true), None);
}

#[test]
fn a_done_report_goes_back_only_from_a_live_worker_whose_tree_has_uncommitted_files() {
    let dir = std::env::temp_dir();
    let tree = Some(dir.to_str().unwrap());
    let (dirty, clean): (&dyn Fn(&Path) -> bool, &dyn Fn(&Path) -> bool) = (&|_| true, &|_| false);
    assert!(sends_back_done(true, true, tree, dirty));
    assert!(!sends_back_done(false, true, tree, dirty));
    assert!(!sends_back_done(true, false, tree, dirty));
    assert!(!sends_back_done(true, true, tree, clean));
    assert!(!sends_back_done(true, true, None, dirty));
    assert!(!sends_back_done(true, true, Some("/nowhere/wt-1-odd-yak"), dirty));
}

fn queue_git(d: &Path, args: &[&str]) {
    let out = std::process::Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@t", "-c", "init.defaultBranch=main", "-c", "commit.gpgsign=false"])
        .args(args)
        .current_dir(d)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

#[test]
fn an_idle_workers_tree_goes_to_the_waiting_item_unless_it_cannot_be_released() {
    let base = std::env::temp_dir().join(format!("harness-queue-test-{}-idle-tree", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let (dir, root) = (base.join("repo"), base.join("worktrees"));
    std::fs::create_dir_all(&dir).unwrap();
    queue_git(&dir, &["init", "-q"]);
    queue_git(&dir, &["commit", "-q", "--allow-empty", "-m", "a"]);
    let slot = root.join("wt-1-odd-yak");
    queue_git(&dir, &["worktree", "add", "-q", "-b", "idle", slot.to_str().unwrap()]);
    let claude = base.join("claude");
    let mut idle = item(1, "p", "checks");
    idle.worktree = Some(slot.to_string_lossy().into_owned());
    idle.worker_session_id = Some("s".into());
    let transcript = crate::sessions::records_dir(&claude, &slot.to_string_lossy()).join("s.jsonl");
    std::fs::create_dir_all(transcript.parent().unwrap()).unwrap();
    let turn = |stop: &str| json!({"type": "assistant", "message": {"stop_reason": stop, "content": [{"type": "text", "text": "x"}]}});
    std::fs::write(&transcript, format!("{}\n", turn("tool_use"))).unwrap();
    let took = std::cell::RefCell::new(Vec::new());
    let items = std::cell::RefCell::new(vec![idle]);
    let hooks = SlotHooks {
        items: &|| Ok(items.borrow().clone()),
        hold: &|_| Ok(()),
        took: &|id, slot| Ok(took.borrow_mut().push((id, slot.to_string()))),
    };
    // A worker mid-turn keeps its tree, with nothing to add to the reason.
    assert_eq!(take_idle_tree(&root, &claude, 4, 2, &hooks), Ok(Err(String::new())));
    assert!(took.borrow().is_empty());
    std::fs::write(&transcript, format!("{}\n", turn("end_turn"))).unwrap();
    // Commits on no branch: the tree stays with its worker.
    queue_git(&slot, &["checkout", "-q", "--detach"]);
    queue_git(&slot, &["commit", "-q", "--allow-empty", "-m", "loose"]);
    assert_eq!(take_idle_tree(&root, &claude, 4, 2, &hooks), Ok(Err("; T1 is idle but keeps its tree: its commits are on no branch".into())));
    assert!(took.borrow().is_empty());
    // Back on its branch, it is released and recorded as taken from item 1.
    queue_git(&slot, &["checkout", "-q", "-B", "idle"]);
    assert_eq!(take_idle_tree(&root, &claude, 4, 2, &hooks), Ok(Ok(())));
    assert_eq!(*took.borrow(), vec![(1, slot.to_string_lossy().into_owned())]);
    // No idle worker: nothing to add to the reason.
    items.borrow_mut().clear();
    assert_eq!(take_idle_tree(&root, &claude, 4, 2, &hooks), Ok(Err(String::new())));
    // A queue that cannot be read, or a record that fails, is an error.
    let broken = SlotHooks { items: &|| Err("no queue".into()), ..hooks };
    assert_eq!(take_idle_tree(&root, &claude, 4, 2, &broken), Err("no queue".into()));
    let mut idle = item(1, "p", "review");
    idle.worktree = Some(slot.to_string_lossy().into_owned());
    idle.worker_session_id = Some("s".into());
    let idle = vec![idle];
    let unrecorded = SlotHooks { items: &|| Ok(idle.clone()), hold: &|_| Ok(()), took: &|_, _| Err("locked".into()) };
    assert_eq!(take_idle_tree(&root, &claude, 4, 2, &unrecorded), Err("locked".into()));
}

#[test]
fn follow_up_work_on_a_pull_request_has_its_branch_detached_and_new_work_its_own_branch() {
    for kind in ["checks", "conflict", "change", "deklonk"] {
        let follow_up = QueueItem { kind: Some(kind.into()), ..Default::default() };
        assert!(matches!(worker_checkout(&follow_up, "b"), crate::git::Checkout::Detached("b")), "{kind}");
    }
    for kind in [Some("review"), None] {
        let new = QueueItem { kind: kind.map(str::to_string), ..Default::default() };
        assert!(matches!(worker_checkout(&new, "b"), crate::git::Checkout::Branch("b")), "{kind:?}");
    }
}

/// A database with projects "Home", "Away" (with a project context) and an archived "Old", and an item Triaging in Home
/// under session "s1"; the connection, the three projects' ids and the item's id.
fn triage_move_db() -> (rusqlite::Connection, [String; 3], i64) {
    let c = db::open(":memory:").unwrap();
    let home = db::create_project(&c, "Home").unwrap().id;
    let away = db::create_project(&c, "Away").unwrap().id;
    db::add_project_context(&c, &away, "/code/away").unwrap();
    let old = db::create_project(&c, "Old").unwrap().id;
    db::archive_project(&c, &old).unwrap();
    let id = db::add_queue_item(&c, &home, "Fix away", &[], "s1", false).unwrap().id;
    (c, [home, away, old], id)
}

#[test]
fn a_triager_naming_another_project_moves_the_item_there_to_triage_again() {
    let (c, [_, away, _], id) = triage_move_db();
    let session = triage_move(&c, id, "s1", &json!({ "move_to": format!(" {away} ") })).unwrap().unwrap();
    let it = db::queue_item(&c, id).unwrap();
    assert_eq!((it.project_id.as_str(), it.state.as_str(), it.triager_session_id.as_deref()), (away.as_str(), "triaging", Some(session.as_str())));
    assert_ne!(session, "s1");
}

#[test]
fn a_triager_naming_its_own_an_archived_or_an_unknown_project_or_none_leaves_the_item() {
    let (c, [home, _, old], id) = triage_move_db();
    for b in [json!({ "move_to": home }), json!({ "move_to": old }), json!({ "move_to": "nope" }), json!({ "move_to": 3 }), json!({})] {
        assert_eq!(triage_move(&c, id, "s1", &b), Ok(None), "{b}");
        let it = db::queue_item(&c, id).unwrap();
        assert_eq!((it.project_id.as_str(), it.state.as_str(), it.triager_session_id.as_deref()), (home.as_str(), "triaging", Some("s1")));
    }
}

#[test]
fn a_triager_whose_item_was_taken_or_deleted_moves_nothing() {
    let (c, [home, away, _], id) = triage_move_db();
    let b = json!({ "move_to": away });
    assert_eq!(triage_move(&c, id, "old-run", &b), Ok(None));
    assert_eq!(db::queue_item(&c, id).unwrap().project_id, home);
    assert_eq!(triage_move(&c, 999, "s1", &b), Ok(None));
}

#[test]
fn a_triage_move_that_fails_part_way_changes_nothing() {
    let (c, [home, _, _], id) = triage_move_db();
    // The project is gone by the time of the move: the hold is rolled back with it.
    assert_eq!(record_triage_move(&c, id, "s1", "gone"), Err("No project with id gone.".into()));
    let it = db::queue_item(&c, id).unwrap();
    assert_eq!((it.project_id.as_str(), it.state.as_str()), (home.as_str(), "triaging"));
}

#[test]
fn a_triager_is_shown_the_other_projects_it_may_move_an_item_to() {
    let (c, [home, away, _], _) = triage_move_db();
    let others = other_projects(db::list_projects(&c, true).unwrap(), &home);
    assert_eq!(others.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Away"]);
    assert_eq!(move_target(&away, &others).map(|p| p.name.as_str()), Some("Away"));
    let bare = db::create_project(&c, "Bare").unwrap();
    assert_eq!(
        other_projects_section(&[others[0].clone(), bare.clone()]),
        format!("\nThe other projects, which move_to may name (id: name, then the paths of its project contexts):\n- {away}: Away (/code/away)\n- {}: Bare (no project contexts)\n", bare.id),
    );
    assert_eq!(other_projects_section(&[]), "");
}

/// Makes `c` refuse every change to a queue item that `when` (SQL on OLD and NEW) picks.
fn refuse_updates(c: &rusqlite::Connection, when: &str) {
    c.execute_batch(&format!("CREATE TRIGGER refuse BEFORE UPDATE ON queue_items WHEN {when} BEGIN SELECT RAISE(ABORT, 'refused'); END;")).unwrap();
}

#[test]
fn a_triage_move_the_database_refuses_changes_nothing() {
    for when in ["NEW.state = 'hold'", "NEW.project_id <> OLD.project_id", "NEW.triager_session_id <> OLD.triager_session_id"] {
        let (c, [home, away, _], id) = triage_move_db();
        refuse_updates(&c, when);
        assert_eq!(record_triage_move(&c, id, "s1", &away), Err("Database error: refused".into()), "{when}");
        let it = db::queue_item(&c, id).unwrap();
        assert_eq!((it.project_id.as_str(), it.state.as_str(), it.triager_session_id.as_deref()), (home.as_str(), "triaging", Some("s1")));
    }
}

#[test]
fn a_triage_move_inside_another_transaction_is_refused() {
    let (c, [_, away, _], id) = triage_move_db();
    c.execute_batch("BEGIN").unwrap();
    assert!(record_triage_move(&c, id, "s1", &away).unwrap_err().contains("transaction"));
}

#[test]
fn a_triage_move_that_cannot_list_the_projects_says_why() {
    let (c, [_, away, _], id) = triage_move_db();
    c.execute_batch("DROP TABLE project_contexts").unwrap();
    assert!(triage_move(&c, id, "s1", &json!({ "move_to": away })).unwrap_err().contains("project_contexts"));
}

#[test]
fn an_agent_without_a_terminal_waits_for_an_open_request_or_a_reply_ending_in_a_question() {
    assert!(json_asking(true, false, false), "a text reply ending in a question");
    assert!(json_asking(false, false, true), "an open request");
    assert!(json_asking(true, true, true), "an open request beside an AskUserQuestion");
    assert!(!json_asking(true, true, false), "an AskUserQuestion with no open request");
    assert!(!json_asking(false, false, false), "nothing to answer");
}

#[test]
fn a_conflict_brief_merges_each_pull_request_once_its_checks_pass_before_the_next() {
    let prs = [conflicting(1, "b1"), db::MergedPr { waits_for_user: true, ..conflicting(2, "b2") }];
    let brief = conflict_brief(&prs);
    assert!(brief.contains("gh pr checks <number> --watch") && brief.contains("gh pr merge <number> --squash --match-head-commit"), "{brief}");
    assert!(brief.contains("before you go on to the next"), "{brief}");
    // One whose item waits for the user is left open for them.
    assert!(brief.contains("- #1 (Title 1): branch `b1`, base branch `main`, in your working tree\n"), "{brief}");
    assert!(brief.contains("- #2 (Title 2): branch `b2`, base branch `main`, in your working tree; it waits for the user: do not merge it\n"), "{brief}");
    // A brief for one pull request says the same.
    let one = conflict_brief(&prs[..1]);
    assert!(one.contains("Resolve the conflicts in pull request #1.\n") && one.contains("gh pr merge <number>"), "{one}");
    assert!(conflict_brief(&prs[1..]).contains("pull request #2; it waits for the user: do not merge it."));
}

#[test]
fn the_joined_message_says_to_merge_it_unless_it_waits_for_the_user() {
    let (c, _, items) = conflict_db("working", Some("%1"));
    join_conflict(&c, &items, "/r", &conflicting(2, "b2")).unwrap();
    let text = &db::pending_messages(&c).unwrap()[0].text;
    assert!(text.contains("merge it once its checks pass") && !text.contains("waits for the user"), "{text}");
    let (c, _, items) = conflict_db("working", Some("%1"));
    join_conflict(&c, &items, "/r", &db::MergedPr { waits_for_user: true, ..conflicting(2, "b2") }).unwrap();
    let text = &db::pending_messages(&c).unwrap()[0].text;
    assert!(text.contains("it waits for the user: do not merge it"), "{text}");
}

#[test]
fn a_saved_pull_request_that_does_not_wait_for_the_user_saves_no_flag() {
    let json = serde_json::to_string(&conflicting(1, "b1")).unwrap();
    assert!(!json.contains("waits_for_user"), "{json}");
    let back: db::MergedPr = serde_json::from_str(&json).unwrap();
    assert!(!back.waits_for_user);
    let waits = serde_json::to_string(&db::MergedPr { waits_for_user: true, ..conflicting(1, "b1") }).unwrap();
    assert!(serde_json::from_str::<db::MergedPr>(&waits).unwrap().waits_for_user);
}
