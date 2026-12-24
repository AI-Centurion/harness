//! An item that owns a pull request in another project's copy of the same repository.

use super::*;
use crate::queue::repo_copies::{copies_of, owner_in_copies, with_items, Copy};

fn copy(project: &str, folder: &str, items: Vec<QueueItem>) -> Copy {
    Copy { project: project.into(), folder: folder.into(), items }
}

/// A git repository in folder `name` of `root`, with `url` as its `origin` remote; returns its path.
fn repository(root: &Path, name: &str, url: Option<&str>) -> String {
    let dir = root.join(name);
    std::fs::create_dir_all(&dir).unwrap();
    let git = |args: &[&str]| assert!(std::process::Command::new("git").current_dir(&dir).args(args).output().unwrap().status.success());
    git(&["init", "-q"]);
    if let Some(url) = url {
        git(&["remote", "add", "origin", url]);
    }
    dir.to_str().unwrap().to_string()
}

/// An item of `kind` in project `project` for pull request `number` in `folder`, on branch `feat-a`.
fn owner(id: i64, project: &str, kind: Option<&str>, folder: &str, number: i64) -> QueueItem {
    QueueItem {
        kind: kind.map(Into::into),
        pr_number: Some(number),
        pr_folder: Some(folder.into()),
        branch: Some("feat-a".into()),
        ..item(id, project, "working")
    }
}

#[test]
fn a_checks_item_on_the_same_branch_in_another_copy_takes_the_pull_request() {
    // The worker that opened #102 in Demo Publisher's copy has its branch.
    let copies = [copy("dlp", "/dlp/demos", vec![]), copy("demo", "/demo/demos", vec![owner(1448, "demo", None, "/demo/demos", 102)])];
    let owner = owner_in_copies(&copies, "checks", 102, "feat-a").map(|(p, i)| (p, i.id));
    assert_eq!(owner, Some(("demo", 1448)));
}

#[test]
fn conflict_and_code_quality_items_in_another_copy_take_the_pull_request() {
    let conflict = QueueItem { state: "queued".into(), ..owner(2, "demo", Some("conflict"), "/demo/demos", 7) };
    let quality = QueueItem { merged_prs: vec![merged(7, "feat-a")], ..owner(3, "demo", Some("tests"), "/demo/demos", 12) };
    let copies = [copy("dlp", "/dlp/demos", vec![]), copy("demo", "/demo/demos", vec![conflict, quality])];
    assert_eq!(owner_in_copies(&copies, "conflict", 7, "feat-a").map(|(_, i)| i.id), Some(2));
    assert_eq!(owner_in_copies(&copies, "clean", 7, "feat-a").map(|(_, i)| i.id), Some(3));
}

#[test]
fn with_no_owner_in_any_copy_nothing_takes_the_pull_request() {
    // An item for another pull request on another branch, and one whose folder is not that copy's.
    let other = QueueItem { branch: Some("feat-b".into()), ..owner(1, "demo", None, "/demo/demos", 8) };
    let elsewhere = owner(2, "demo", Some("checks"), "/dlp/demos", 7);
    let copies = [copy("dlp", "/dlp/demos", vec![]), copy("demo", "/demo/demos", vec![other, elsewhere])];
    assert!(owner_in_copies(&copies, "checks", 7, "feat-c").is_none());
}

#[test]
fn the_folders_own_copy_is_first_and_a_copy_of_another_repository_is_left_out() {
    let root = std::env::temp_dir().join(format!("harness-queue-test-{}-repo-copies", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let repo = |name: &str, url: Option<&str>| repository(&root, name, url);
    let dlp = repo("dlp", Some("git@github.com:AdeptMind/demos.adeptmind.app.git"));
    let demo = repo("demo", Some("https://github.com/adeptmind/Demos.AdeptMind.app"));
    let other = repo("other", Some("git@github.com:AdeptMind/auto-dlp.git"));
    let bare = repo("bare", None);
    let (c, ids) = projects_db(&["Demo Publisher", "Auto DLP"]);
    for (p, f) in [(&ids[0], &demo), (&ids[1], &other), (&ids[1], &dlp), (&ids[1], &bare)] {
        db::add_project_context(&c, p, f).unwrap();
    }
    let projects = db::list_projects(&c, false).unwrap();
    assert_eq!(copies_of(&projects, &dlp), [(ids[1].clone(), dlp.clone()), (ids[0].clone(), demo.clone())]);
    assert_eq!(copies_of(&projects, &bare), [(ids[1].clone(), bare.clone())]);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn pull_requests_of_a_conversation_that_moved_to_another_branch_are_its_projects_from_either_copy() {
    let root = std::env::temp_dir().join(format!("harness-queue-test-{}-moved-branch", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let crm = repository(&root, "crm", Some("https://github.com/adeptmind/crm"));
    let desk = repository(&root, "desk", Some("git@github.com:AdeptMind/crm.git"));
    let (c, ids) = projects_db(&["CRM", "DLP Desk"]);
    db::add_project_context(&c, &ids[0], &crm).unwrap();
    db::add_project_context(&c, &ids[1], &desk).unwrap();
    let conversation = add_item(&c, &ids[1], "talking");
    db::set_branch(&c, conversation, "first").unwrap();
    db::set_branch(&c, conversation, "second").unwrap();
    let db = std::sync::Mutex::new(c);
    for folder in [&crm, &desk] {
        let mut prs = json!([{"number": 182, "headRefName": "first"}, {"number": 184, "headRefName": "second"}, {"number": 185, "headRefName": "mine"}]);
        mark_agent_projects_in(&db, folder, &mut prs).unwrap();
        let projects: Vec<_> = prs.as_array().unwrap().iter().map(|p| p["agentProject"].as_str()).collect();
        assert_eq!(projects, [Some(ids[1].as_str()), Some(ids[1].as_str()), None], "read from {folder}");
    }
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn each_copy_gets_its_projects_items_and_the_folders_own_are_not_read_again() {
    let (c, ids) = projects_db(&["Demo Publisher", "Auto DLP"]);
    let theirs = add_item(&c, &ids[0], "queued");
    add_item(&c, &ids[1], "queued");
    // The folder's own project passes its items in; the one in its database is not read.
    let own = [item(9, &ids[1], "working")];
    let copies = [(ids[1].clone(), "/dlp/demos".to_string()), (ids[0].clone(), "/demo/demos".to_string())];
    let found = with_items(&c, &copies, &ids[1], &own).unwrap();
    let seen: Vec<_> = found.iter().map(|k| (k.project.as_str(), k.folder.as_str(), k.items.iter().map(|i| i.id).collect::<Vec<_>>())).collect();
    assert_eq!(seen, [(ids[1].as_str(), "/dlp/demos", vec![9]), (ids[0].as_str(), "/demo/demos", vec![theirs])]);
}

#[test]
fn a_failed_read_of_another_projects_items_is_an_error() {
    let (c, ids) = projects_db(&["Demo Publisher", "Auto DLP"]);
    c.execute_batch("DROP TABLE queue_items").unwrap();
    let copies = [(ids[1].clone(), "/dlp/demos".to_string()), (ids[0].clone(), "/demo/demos".to_string())];
    assert!(with_items(&c, &copies, &ids[1], &[]).is_err());
}
