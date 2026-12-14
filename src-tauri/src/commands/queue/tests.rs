use super::*;

#[test]
fn only_a_fable_caller_adds_cleanup_items() {
    assert!(cleanup_allowed(Some("fable")).is_ok());
    for model in [Some("opus"), Some("sonnet"), Some("haiku"), None] {
        assert!(cleanup_allowed(model).unwrap_err().contains("harness queue add"));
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
fn a_worker_given_a_new_tree_is_told_its_path_branch_and_whether_its_files_came_back() {
    let slot = Path::new("/h/wt-3-odd-yak");
    assert_eq!(new_tree_answer(slot, "b", true), "/h/wt-3-odd-yak, with b checked out; your uncommitted files were restored. Work only there.");
    assert_eq!(new_tree_answer(slot, "b", false), "/h/wt-3-odd-yak, with b checked out. Work only there.");
    assert_eq!(left_in("/h/wt-1-odd-yak"), "harness: left in /h/wt-1-odd-yak on ");
}
