use super::*;

#[test]
fn only_a_fable_caller_adds_cleanup_items() {
    assert!(cleanup_allowed(Some("fable")).is_ok());
    for model in [Some("opus"), Some("sonnet"), Some("haiku"), None] {
        assert!(cleanup_allowed(model).unwrap_err().contains("harness-command queue add"));
    }
}


#[test]
fn a_worker_keeps_the_tree_recorded_on_it_while_its_folder_is_there() {
    let dir = std::env::temp_dir();
    let held = db::QueueItem { worktree: Some(dir.to_string_lossy().into_owned()), ..Default::default() };
    assert_eq!(kept_tree(&held), Some(dir.to_str().unwrap()));
    let gone = db::QueueItem { worktree: Some("/nowhere/wt-2-odd-yak".into()), ..Default::default() };
    assert_eq!(kept_tree(&gone), None);
    assert_eq!(kept_tree(&db::QueueItem::default()), None);
}

#[test]
fn a_worker_is_told_its_folder_branch_report_file_and_whether_its_files_came_back() {
    let (slot, report) = (Path::new("/h/wt-3-odd-yak"), Path::new("/r/7.md"));
    assert_eq!(worker_answer(slot, "b", report, true), "Folder: /h/wt-3-odd-yak\nBranch: b\nReport file: /r/7.md\nYour uncommitted files were restored.\nWork only in that folder.");
    assert_eq!(worker_answer(slot, "b", report, false), "Folder: /h/wt-3-odd-yak\nBranch: b\nReport file: /r/7.md\nWork only in that folder.");
    assert_eq!(left_in("/h/wt-1-odd-yak"), "harness: left in /h/wt-1-odd-yak on ");
}

#[test]
fn a_workers_report_file_is_in_the_apps_queue_reports_folder() {
    assert_eq!(report_path("/u", 7), Path::new(&format!("/u/Library/Application Support/{}/queue-reports/7.md", identifier())));
}

fn waiting_item() -> (Connection, db::QueueItem) {
    let conn = db::open(":memory:").unwrap();
    let p = db::create_project(&conn, "p").unwrap();
    let id = db::add_untriaged_item(&conn, &p.id, "One").unwrap();
    let item = db::queue_item(&conn, id).unwrap();
    (conn, item)
}

#[test]
fn a_tree_got_at_once_ends_the_wait_without_recording_one() {
    let (conn, item) = waiting_item();
    let got = try_for_tree(&conn, &item, &|| Ok(git::Take::Got("/h/wt-1".into())), &|_| panic!("no pause"));
    assert_eq!(got, Ok(std::path::PathBuf::from("/h/wt-1")));
    assert_eq!(db::queue_item(&conn, item.id).unwrap().waiting, None);
}

/// `try_for_tree` with a take that waits for `reasons` in turn, then gets `/h/wt-1`: what it returned, how many times
/// it called the take, the pauses it made, and the item afterwards.
fn try_full_pool(reasons: &[&str]) -> TriedPool {
    try_pool(&reasons.iter().map(|r| git::Take::Wait(r.to_string())).collect::<Vec<_>>())
}

type TriedPool = (Result<std::path::PathBuf, String>, usize, Vec<std::time::Duration>, db::QueueItem);

/// `try_full_pool` with a take that gives each of `takes` in turn.
fn try_pool(takes: &[git::Take]) -> TriedPool {
    let (conn, item) = waiting_item();
    let tries = std::cell::Cell::new(0);
    let pauses = std::cell::RefCell::new(Vec::new());
    let take = || {
        tries.set(tries.get() + 1);
        Ok(match takes.get(tries.get() - 1) {
            None => git::Take::Got("/h/wt-1".into()),
            Some(git::Take::Got(slot)) => git::Take::Got(slot.clone()),
            Some(git::Take::Wait(reason)) => git::Take::Wait(reason.clone()),
            Some(git::Take::DiskFull(reason)) => git::Take::DiskFull(reason.clone()),
        })
    };
    let got = try_for_tree(&conn, &item, &take, &|d| pauses.borrow_mut().push(d));
    (got, tries.get(), pauses.into_inner(), db::queue_item(&conn, item.id).unwrap())
}

#[test]
fn a_full_pool_is_tried_every_10_seconds_for_2_minutes_then_says_so_and_records_why_on_the_item() {
    let reasons = vec!["all 4 in use"; 13];
    let (got, tries, pauses, after) = try_full_pool(&reasons);
    assert_eq!(got, Err("No working tree after 2 minutes: all 4 in use. Run this command again to keep waiting; this item keeps its place in the line.".into()));
    assert_eq!(tries, 13);
    assert_eq!(pauses, vec![std::time::Duration::from_secs(10); 12]);
    assert_eq!(after.waiting.as_deref(), Some("all 4 in use"));
    assert!(after.waiting_since.is_some());
}

#[test]
fn a_wait_that_ends_says_the_last_reason() {
    let mut reasons = vec!["all 4 in use"; 12];
    reasons.push("another conversation has waited longer");
    let got = try_full_pool(&reasons).0.unwrap_err();
    assert!(got.starts_with("No working tree after 2 minutes: another conversation has waited longer. Run this command again"), "{got}");
}

/// Runs git in `dir` and returns what it printed.
fn git_in(dir: &Path, args: &[&str]) -> String {
    let id = ["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false"];
    let out = std::process::Command::new("git").args(id).args(args).current_dir(dir).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// A home folder with a repository whose default branch is `main`, and a pool with one detached tree of it, held by a
/// conversation that began to wait after an older one did.
struct WaitingPair {
    conn: Connection,
    home: std::path::PathBuf,
    repo: String,
    tree: std::path::PathBuf,
    older: i64,
    asking: i64,
}

fn waiting_pair(label: &str) -> WaitingPair {
    let home = std::env::temp_dir().join(format!("harness-reuse-home-{label}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    let repo = home.join("repo");
    std::fs::create_dir_all(&repo).unwrap();
    git_in(&repo, &["init", "-q", "-b", "main"]);
    git_in(&repo, &["commit", "-q", "--allow-empty", "-m", "a"]);
    git_in(&repo, &["update-ref", "refs/remotes/origin/main", "main"]);
    git_in(&repo, &["symbolic-ref", "refs/remotes/origin/HEAD", "refs/remotes/origin/main"]);
    let tree = git::pool(&home).join("wt-1-odd-yak");
    git_in(&repo, &["worktree", "add", "-q", "--detach", tree.to_str().unwrap()]);
    let conn = db::open(":memory:").unwrap();
    let p = db::create_project(&conn, "p").unwrap();
    let [older, asking] = ["Older", "Asking"].map(|t| db::add_conversation(&conn, &p.id, t, &[], "").unwrap().id);
    db::set_worktree(&conn, asking, tree.to_str()).unwrap();
    for (id, ago) in [(older, 60), (asking, 30)] {
        db::set_waiting(&conn, id, Some("all 1 are in use")).unwrap();
        conn.execute("UPDATE queue_items SET waiting_since = waiting_since - ?2 WHERE id = ?1", [id, ago]).unwrap();
    }
    WaitingPair { conn, repo: repo.to_string_lossy().into_owned(), home, tree, older, asking }
}

#[test]
fn a_conversation_gets_its_own_clean_tree_back_while_an_older_one_waits() {
    let WaitingPair { conn, home, repo, tree, older, asking } = waiting_pair("clean");
    let before = db::queue_item(&conn, older).unwrap();
    assert_eq!(take_for_conversation(&conn, asking, &home, &repo, "next"), Ok(git::Take::Got(tree.clone())));
    assert_eq!(git_in(&tree, &["branch", "--show-current"]), "next");
    let after = db::queue_item(&conn, asking).unwrap();
    assert_eq!((after.worktree.as_deref(), after.waiting, after.waiting_since), (tree.to_str(), None, None));
    let still = db::queue_item(&conn, older).unwrap();
    assert!(before.waiting_since.is_some());
    assert_eq!((still.waiting, still.waiting_since), (before.waiting, before.waiting_since));
}

#[test]
fn a_conversation_whose_tree_has_uncommitted_files_waits_in_line() {
    let WaitingPair { conn, home, repo, tree, asking, .. } = waiting_pair("dirty");
    std::fs::write(tree.join("loose.txt"), "x").unwrap();
    assert_eq!(take_for_conversation(&conn, asking, &home, &repo, "next"), Ok(git::Take::Wait("another conversation has waited longer".into())));
    assert_eq!(std::fs::read_to_string(tree.join("loose.txt")).unwrap(), "x");
    assert_eq!(git_in(&tree, &["branch", "--show-current"]), "");
    assert_eq!(db::queue_item(&conn, asking).unwrap().worktree.as_deref(), tree.to_str());
}

#[test]
fn a_tree_freed_while_waiting_is_taken_on_the_next_try() {
    let (got, tries, pauses, _) = try_full_pool(&["all 4 in use", "all 4 in use"]);
    assert_eq!(got, Ok(std::path::PathBuf::from("/h/wt-1")));
    assert_eq!(tries, 3);
    assert_eq!(pauses.len(), 2);
}

#[test]
fn a_full_disk_says_so_after_one_try() {
    let (got, tries, pauses, after) = try_pool(&[git::Take::DiskFull("the disk is too full: 3.0 GB free, 10 GB needed".into())]);
    assert_eq!(got, Err("No working tree: the disk is too full: 3.0 GB free, 10 GB needed. Free some disk space, then try again.".into()));
    assert_eq!(tries, 1);
    assert!(pauses.is_empty());
    assert_eq!(after.waiting.as_deref(), Some("the disk is too full: 3.0 GB free, 10 GB needed"));
}

#[test]
fn a_take_that_fails_ends_the_wait_with_its_error() {
    let (conn, item) = waiting_item();
    let got = try_for_tree(&conn, &item, &|| Err("no queue".into()), &|_| panic!("no pause"));
    assert_eq!(got, Err("no queue".into()));
    assert_eq!(db::queue_item(&conn, item.id).unwrap().waiting, None);
}

#[test]
fn worktree_help_prints_the_usage_and_takes_no_tree() {
    for flag in ["--help", "-h"] {
        let help = worktree_cli(&args(&[flag])).unwrap();
        assert!(help.starts_with("Usage: harness-command worktree <branch>\n\nTake a working tree"), "{help}");
        assert_eq!(worktree_cli(&args(&["b", flag])), Ok(help));
    }
}

#[test]
fn worktree_rejects_an_option_it_does_not_know() {
    assert_eq!(worktree_cli(&args(&["--bogus"])), Err("Unknown option --bogus\nUsage: harness-command worktree <branch>".into()));
    assert_eq!(worktree_options(&args(&["b", "-x"])), Err("Unknown option -x\nUsage: harness-command worktree <branch>".into()));
    assert_eq!(worktree_options(&args(&["b"])), Ok(None));
    assert_eq!(worktree_options(&[]), Ok(None));
}

// `harness item tick`: the brief file and the item's `updated_at`, which makes the open brief read it again.

/// A brief file with one open box and one other, in a folder of its own; its path.
fn brief_file(label: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("harness-tick-{label}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("1.md");
    std::fs::write(&path, "## Approach\n- [ ] Add the line\n- [ ] Run the tests\n").unwrap();
    path
}

/// An item whose `updated_at` is `old`, so a write that moves it shows.
fn stale_item() -> (Connection, i64) {
    let (conn, item) = waiting_item();
    conn.execute("UPDATE queue_items SET updated_at = 'old' WHERE id = ?1", [item.id]).unwrap();
    (conn, item.id)
}

#[test]
fn a_tick_rewrites_the_box_and_moves_the_items_update_time() {
    let (conn, id) = stale_item();
    let path = brief_file("ok");
    tick_brief(&conn, &path, id, "Add the line").unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "## Approach\n- [x] Add the line\n- [ ] Run the tests\n");
    assert_ne!(db::queue_item(&conn, id).unwrap().updated_at, "old");
}

#[test]
fn a_tick_that_matches_no_box_changes_neither_the_file_nor_the_item() {
    let (conn, id) = stale_item();
    let path = brief_file("none");
    assert_eq!(tick_brief(&conn, &path, id, "Deploy"), Err("No unticked box matches \"Deploy\".".into()));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "## Approach\n- [ ] Add the line\n- [ ] Run the tests\n");
    assert_eq!(db::queue_item(&conn, id).unwrap().updated_at, "old");
}

#[test]
fn a_tick_without_a_brief_file_says_where_it_looked() {
    let (conn, id) = stale_item();
    let path = std::env::temp_dir().join("harness-tick-missing").join("1.md");
    let err = tick_brief(&conn, &path, id, "Add the line").unwrap_err();
    assert!(err.starts_with(&format!("Could not read the ticket of item {id} at {}: ", path.display())), "{err}");
    assert_eq!(db::queue_item(&conn, id).unwrap().updated_at, "old");
}

#[test]
fn a_tick_into_a_read_only_file_says_it_could_not_write() {
    let (conn, id) = stale_item();
    let path = brief_file("readonly");
    let mut perms = std::fs::metadata(&path).unwrap().permissions();
    perms.set_readonly(true);
    std::fs::set_permissions(&path, perms).unwrap();
    let err = tick_brief(&conn, &path, id, "Add the line").unwrap_err();
    assert!(err.starts_with(&format!("Could not write {}: ", path.display())), "{err}");
    assert_eq!(db::queue_item(&conn, id).unwrap().updated_at, "old");
    let mut perms = std::fs::metadata(&path).unwrap().permissions();
    // Makes the test's own temporary file writable again, which others may write then too.
    #[allow(clippy::permissions_set_readonly_false)]
    perms.set_readonly(false);
    std::fs::set_permissions(&path, perms).unwrap();
}

#[test]
fn a_tick_reports_a_database_that_cannot_be_written() {
    let path = brief_file("nodb");
    assert!(tick_brief(&Connection::open_in_memory().unwrap(), &path, 1, "Add the line").unwrap_err().contains("queue_items"));
}

/// A home folder with the app's database, holding one item, and that item's brief file; the home and the item's id.
fn tick_home(label: &str) -> (std::path::PathBuf, i64) {
    let home = std::env::temp_dir().join(format!("harness-tick-home-{label}-{}", std::process::id()));
    let data = home.join(format!("Library/Application Support/{}", identifier()));
    std::fs::create_dir_all(data.join("queue-briefs")).unwrap();
    let conn = db::open(data.join("harness.db").to_str().unwrap()).unwrap();
    let p = db::create_project(&conn, "p").unwrap();
    let id = db::add_untriaged_item(&conn, &p.id, "One").unwrap();
    conn.execute("UPDATE queue_items SET updated_at = 'old' WHERE id = ?1", [id]).unwrap();
    std::fs::write(data.join(format!("queue-briefs/{id}.md")), "- [ ] Add the line\n").unwrap();
    (home, id)
}

fn brief_home(label: &str, brief: Option<&str>) -> (std::path::PathBuf, i64) {
    let (home, id) = tick_home(label);
    let file = home.join(format!("Library/Application Support/{}/queue-briefs/{id}.md", identifier()));
    match brief {
        Some(text) => std::fs::write(file, text).unwrap(),
        None => std::fs::remove_file(file).unwrap(),
    }
    (home, id)
}

fn args(words: &[&str]) -> Vec<String> {
    words.iter().map(|w| w.to_string()).collect()
}

#[test]
fn item_tick_ticks_the_box_in_the_brief_under_home_and_moves_the_item() {
    let (home, id) = tick_home("ok");
    item_tick_in(home.to_str(), &args(&[&format!("T{id}"), "Add the line"])).unwrap();
    let data = home.join(format!("Library/Application Support/{}", identifier()));
    assert_eq!(std::fs::read_to_string(data.join(format!("queue-briefs/{id}.md"))).unwrap(), "- [x] Add the line\n");
    let conn = db::open_existing(data.join("harness.db")).unwrap();
    assert_ne!(db::queue_item(&conn, id).unwrap().updated_at, "old");
}

#[test]
fn item_tick_takes_the_number_with_a_hash() {
    let (home, id) = tick_home("hash");
    assert_eq!(item_tick_in(home.to_str(), &args(&[&format!("#{id}"), "Add the line"])), Ok(()));
}

#[test]
fn item_tick_without_two_words_says_how_to_use_it() {
    let usage = Err("Usage: harness-command item tick <number> \"<box text>\"".to_string());
    assert_eq!(item_tick(&args(&["1"])), usage);
    assert_eq!(item_tick_in(Some("/h"), &args(&["1", "a", "b"])), usage);
}

#[test]
fn item_tick_refuses_a_word_that_is_not_an_item_number() {
    assert_eq!(item_tick_in(Some("/h"), &args(&["x1", "a"])), Err("x1 is not a queue item number.".into()));
}

#[test]
fn item_tick_without_home_says_so() {
    assert_eq!(item_tick_in(None, &args(&["1", "a"])), Err("HOME is not set.".into()));
}

#[test]
fn item_tick_without_the_apps_database_says_where_it_looked() {
    let home = std::env::temp_dir().join(format!("harness-tick-home-nodb-{}", std::process::id()));
    let err = item_tick_in(home.to_str(), &args(&["1", "a"])).unwrap_err();
    let db = home.join(format!("Library/Application Support/{}/harness.db", identifier()));
    assert!(err.starts_with(&format!("Could not open {}: ", db.display())), "{err}");
}

/// A home folder with the app's database, holding a running conversation, an ended one and a queue item; the home and
/// their ids, in that order.
fn message_home(label: &str) -> (std::path::PathBuf, [i64; 3]) {
    let home = std::env::temp_dir().join(format!("harness-message-home-{label}-{}", std::process::id()));
    let data = home.join(format!("Library/Application Support/{}", identifier()));
    std::fs::create_dir_all(&data).unwrap();
    let conn = db::open(data.join("harness.db").to_str().unwrap()).unwrap();
    let p = db::create_project(&conn, "p").unwrap();
    let talking = db::add_conversation(&conn, &p.id, "Watch the logs", &[], "").unwrap().id;
    let ended = db::add_conversation(&conn, &p.id, "Old talk", &[], "").unwrap().id;
    db::archive_queue_item(&conn, ended, false).unwrap();
    let queued = db::add_untriaged_item(&conn, &p.id, "One").unwrap();
    (home, [talking, ended, queued])
}

/// The messages waiting in `home`'s database, as (item, text, whether Harness posts it as its own message).
fn pending_in(home: &Path) -> Vec<(i64, String, bool)> {
    let conn = db::open_existing(home.join(format!("Library/Application Support/{}/harness.db", identifier()))).unwrap();
    db::pending_messages(&conn).unwrap().into_iter().map(|m| (m.item_id, m.text, m.harness)).collect()
}

#[test]
fn message_leaves_the_trimmed_text_for_a_running_conversation() {
    let (home, [talking, ..]) = message_home("ok");
    let said = message_in(home.to_str(), &args(&[&format!("T{talking}"), "  check the logs \n"])).unwrap();
    assert_eq!(said, format!("Left the message for conversation {talking}; Harness posts it there within a few seconds while it runs."));
    assert_eq!(pending_in(&home), [(talking, "check the logs".to_string(), true)]);
}

#[test]
fn message_refuses_an_item_that_is_not_a_conversation_and_one_that_has_ended() {
    let (home, [_, ended, queued]) = message_home("refused");
    assert_eq!(message_in(home.to_str(), &args(&[&queued.to_string(), "hi"])), Err(format!("Item {queued} is not a conversation.")));
    assert_eq!(message_in(home.to_str(), &args(&[&format!("#{ended}"), "hi"])), Err(format!("Conversation {ended} has ended.")));
    assert_eq!(message_in(home.to_str(), &args(&["999", "hi"])), Err("There is no queue item 999.".into()));
    assert_eq!(pending_in(&home), []);
}

#[test]
fn message_without_two_words_says_how_to_use_it() {
    let usage = Err("Usage: harness-command message <number> \"<text>\"".to_string());
    assert_eq!(message_cli(&args(&["1"])), usage);
    assert_eq!(message_in(Some("/h"), &args(&["1", "a", "b"])), usage);
}

#[test]
fn message_refuses_a_bad_number_and_empty_or_long_text() {
    assert_eq!(message_in(Some("/h"), &args(&["x1", "a"])), Err("x1 is not a queue item number.".into()));
    assert_eq!(message_in(Some("/h"), &args(&["1", " \n"])), Err("The message is empty.".into()));
    let long = "a".repeat(MAX_TEXT + 1);
    assert_eq!(message_in(Some("/h"), &args(&["1", &long])), Err(format!("The message is longer than {} characters.", MAX_TEXT)));
}

#[test]
fn message_without_home_says_so() {
    assert_eq!(message_in(None, &args(&["1", "a"])), Err("HOME is not set.".into()));
}

#[test]
fn message_without_the_apps_database_says_where_it_looked() {
    let home = std::env::temp_dir().join(format!("harness-message-home-nodb-{}", std::process::id()));
    let err = message_in(home.to_str(), &args(&["1", "a"])).unwrap_err();
    let db = home.join(format!("Library/Application Support/{}/harness.db", identifier()));
    assert!(err.starts_with(&format!("Could not open {}: ", db.display())), "{err}");
}

#[test]
fn message_reports_a_database_that_cannot_take_the_message() {
    let (home, [talking, ..]) = message_home("broken");
    let conn = db::open_existing(home.join(format!("Library/Application Support/{}/harness.db", identifier()))).unwrap();
    conn.execute_batch("CREATE TRIGGER refuse BEFORE INSERT ON pending_messages BEGIN SELECT RAISE(ABORT, 'refused'); END;").unwrap();
    assert_eq!(message_in(home.to_str(), &args(&[&talking.to_string(), "hi"])), Err("Database error: refused".into()));
}

/// A home folder with the app's database: projects "Alpha" (with a project context), "Beta", "beta" and an archived
/// "Old", and a queued item in Alpha; the home, the four projects' ids and the item's id.
fn move_home(label: &str) -> (std::path::PathBuf, [String; 4], i64) {
    let home = std::env::temp_dir().join(format!("harness-move-home-{label}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    let data = home.join(format!("Library/Application Support/{}", identifier()));
    std::fs::create_dir_all(&data).unwrap();
    let conn = db::open(data.join("harness.db").to_str().unwrap()).unwrap();
    let ids = ["Alpha", "Beta", "beta", "Old"].map(|n| db::create_project(&conn, n).unwrap().id);
    db::add_project_context(&conn, &ids[0], "/code/alpha").unwrap();
    db::archive_project(&conn, &ids[3]).unwrap();
    let id = db::add_queue_item(&conn, &ids[0], "Fix it", &[], "s", false).unwrap().id;
    conn.execute("UPDATE queue_items SET state = 'queued' WHERE id = ?1", [id]).unwrap();
    (home, ids, id)
}

fn conn_in(home: &Path) -> Connection {
    db::open_existing(home.join(format!("Library/Application Support/{}/harness.db", identifier()))).unwrap()
}

#[test]
fn queue_move_takes_a_project_by_its_name_ignoring_case() {
    let (home, [_, _, _, _], id) = move_home("name");
    let conn = conn_in(&home);
    let gamma = db::create_project(&conn, "Gamma").unwrap().id;
    let said = queue_move_in(home.to_str(), &args(&[&format!("T{id}"), "GAMMA"])).unwrap();
    assert_eq!(said, format!("Moved item {id} to the bottom of Gamma's queue; it is triaged again there."));
    let it = db::queue_item(&conn, id).unwrap();
    // With no triager session, the app's queue loop starts one.
    assert_eq!((it.project_id.as_str(), it.state.as_str(), it.triager_session_id), (gamma.as_str(), "triaging", None));
    assert_eq!(db::untriaged(&conn), Ok(vec![id]));
}

#[test]
fn queue_move_takes_a_project_by_its_id() {
    let (home, [_, beta, ..], id) = move_home("id");
    assert_eq!(queue_move_in(home.to_str(), &args(&[&id.to_string(), &beta])), Ok(format!("Moved item {id} to the bottom of Beta's queue; it is triaged again there.")));
    assert_eq!(db::queue_item(&conn_in(&home), id).unwrap().project_id, beta);
}

#[test]
fn queue_move_refuses_an_item_a_worker_has() {
    let (home, [_, beta, ..], id) = move_home("working");
    conn_in(&home).execute("UPDATE queue_items SET state = 'working' WHERE id = ?1", [id]).unwrap();
    assert_eq!(queue_move_in(home.to_str(), &args(&[&id.to_string(), &beta])), Err(format!("Item {id} is working: only a queued or held item can be moved.")));
}

#[test]
fn queue_move_refuses_an_unknown_or_shared_name_and_lists_the_projects() {
    let (home, [alpha, beta, beta2, _], id) = move_home("names");
    let list = format!("{beta2}  beta\n{beta}  Beta\n{alpha}  Alpha  /code/alpha");
    let n = id.to_string();
    assert_eq!(queue_move_in(home.to_str(), &args(&[&n, "Old"])), Err(format!("No project is named Old. The projects:\n{list}")));
    assert_eq!(queue_move_in(home.to_str(), &args(&[&n, "BETA"])), Err(format!("More than one project is named BETA; name it by its id. The projects:\n{list}")));
    assert_eq!(queue_projects_in(home.to_str(), &[]), Ok(list));
}

#[test]
fn queue_move_refuses_a_missing_item_and_its_own_project() {
    let (home, [alpha, ..], id) = move_home("missing");
    assert_eq!(queue_move_in(home.to_str(), &args(&["999", "Alpha"])), Err("There is no queue item 999.".into()));
    assert_eq!(queue_move_in(home.to_str(), &args(&[&id.to_string(), &alpha])), Err(format!("Item {id} is already in Alpha.")));
}

#[test]
fn queue_move_and_projects_say_how_to_use_them_and_need_home() {
    assert_eq!(queue_move(&args(&["1"])), Err("Usage: harness-command queue move <number> <project name or id>".into()));
    assert_eq!(queue_projects(&args(&["x"])), Err("Usage: harness-command queue projects".into()));
    assert_eq!(queue_move_in(Some("/h"), &args(&["x1", "a"])), Err("x1 is not a queue item number.".into()));
    assert_eq!(queue_move_in(None, &args(&["1", "a"])), Err("HOME is not set.".into()));
    assert_eq!(queue_projects_in(None, &[]), Err("HOME is not set.".into()));
}

#[test]
fn queue_move_and_projects_report_a_database_they_cannot_open_or_read() {
    let home = std::env::temp_dir().join(format!("harness-move-home-nodb-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    assert!(queue_move_in(home.to_str(), &args(&["1", "a"])).unwrap_err().starts_with("Could not open"));
    assert!(queue_projects_in(home.to_str(), &[]).unwrap_err().starts_with("Could not open"));
    let data = home.join(format!("Library/Application Support/{}", identifier()));
    std::fs::create_dir_all(&data).unwrap();
    Connection::open(data.join("harness.db")).unwrap().execute_batch("CREATE TABLE projects (x)").unwrap();
    assert!(queue_move_in(home.to_str(), &args(&["1", "a"])).unwrap_err().contains("projects"));
    assert!(queue_projects_in(home.to_str(), &[]).unwrap_err().contains("projects"));
}

#[test]
fn item_open_boxes_prints_each_unticked_box_and_tick_takes_the_line() {
    let (home, id) = brief_home("open", Some("- [ ] First box\n  - [ ] Second box\n- [x] Done box\n"));
    let out = item_open_boxes_in(home.to_str(), &args(&[&format!("#{id}")])).unwrap();
    assert_eq!(out, "First box\nSecond box");
    for line in out.lines() {
        item_tick_in(home.to_str(), &args(&[&id.to_string(), line])).unwrap();
    }
}

#[test]
fn item_open_boxes_says_when_every_box_is_ticked_or_there_are_none() {
    let (home, id) = brief_home("ticked", Some("- [x] Done\n"));
    let n = id.to_string();
    assert_eq!(item_open_boxes_in(home.to_str(), &args(&[&n])), Ok(format!("Every box in item {id}'s brief is ticked.")));
    let (home, id) = brief_home("none", Some("Just text\n"));
    assert_eq!(item_open_boxes_in(home.to_str(), &args(&[&id.to_string()])), Ok(format!("Item {id}'s brief has no boxes.")));
}

#[test]
fn item_open_boxes_names_the_item_when_it_has_no_brief_and_checks_its_arguments() {
    let (home, id) = brief_home("missing", None);
    assert_eq!(item_open_boxes_in(home.to_str(), &args(&[&id.to_string()])), Err(format!("Item {id} has no brief file.")));
    let usage = Err("Usage: harness-command item open-boxes <number>".to_string());
    assert_eq!(item_open_boxes(&args(&[])), usage);
    assert_eq!(item_open_boxes_in(Some("/h"), &args(&["1", "2"])), usage);
    assert_eq!(item_open_boxes_in(Some("/h"), &args(&["x1"])), Err("x1 is not a queue item number.".into()));
    assert_eq!(item_open_boxes_in(None, &args(&["1"])), Err("HOME is not set.".into()));
}

#[test]
fn the_app_lists_and_ticks_a_brief_at_its_own_path() {
    let (home, id) = brief_home("app", Some("- [ ] First box\n- [x] Done box\n"));
    let path = home.join(format!("Library/Application Support/{}/queue-briefs/{id}.md", identifier()));
    assert_eq!(item_number(&format!("T{id}")), Ok(id));
    assert_eq!(brief_open_boxes(&path, id), Ok("First box".into()));
    tick_brief(&app_db_in(home.to_str().unwrap()).unwrap(), &path, id, "First box").unwrap();
    assert_eq!(brief_open_boxes(&path, id), Ok(format!("Every box in item {id}'s brief is ticked.")));
    assert_eq!(brief_open_boxes(&home.join("none.md"), id), Err(format!("Item {id} has no brief file.")));
    assert!(brief_open_boxes(&home, id).unwrap_err().starts_with(&format!("Could not read {}: ", home.display())));
}
