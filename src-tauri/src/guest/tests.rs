use super::*;
use crate::db;
use serde_json::json;

const DANIEL: &str = "daniel@x.com";

/// Projects A (folder /code/a) and B (folder /code/b), and a chat about A that Daniel is invited to.
struct World {
    c: Connection,
    a: String,
    b: String,
    chat: i64,
}

fn world() -> World {
    let c = db::open(":memory:").unwrap();
    let a = db::create_project(&c, "A").unwrap().id;
    let b = db::create_project(&c, "B").unwrap().id;
    db::add_project_context(&c, &a, "/code/a").unwrap();
    db::add_project_context(&c, &b, "/code/b").unwrap();
    let chat = shared::new_chat(&c, "About A", false, std::slice::from_ref(&a))
        .unwrap()
        .id;
    shared::invite(&c, chat, DANIEL, "Daniel").unwrap();
    World { c, a, b, chat }
}

fn no_worktrees(folders: Vec<String>) -> Vec<String> {
    folders
}

fn go(w: &World, cmd: &str, args: Value) -> Result<(), String> {
    check(&w.c, DANIEL, cmd, &args, no_worktrees)
}

const OUTSIDE: &str = "That is not in any of your chats.";

#[test]
fn every_read_or_chat_command_has_a_guest_rule_and_every_rule_a_read_or_chat_command() {
    for (cmd, l) in crate::access::LABELS {
        if matches!(l, Label::Read | Label::Chat) {
            assert!(
                GUEST.iter().any(|(n, _)| n == cmd),
                "{cmd} has no guest rule in guest.rs GUEST"
            );
        }
    }
    for (cmd, _) in GUEST {
        assert!(
            matches!(label(cmd), Some(Label::Read | Label::Chat)),
            "{cmd} has a guest rule but is not labelled Read or Chat"
        );
    }
    let mut names: Vec<_> = GUEST.iter().map(|(n, _)| *n).collect();
    names.sort_unstable();
    let before = names.len();
    names.dedup();
    assert_eq!(names.len(), before);
}

#[test]
fn private_own_write_and_unknown_commands_are_refused() {
    let w = world();
    for cmd in [
        "get_settings",
        "save_seen",
        "add_queue_item",
        "new_chat",
        "create_invite_link",
        "no_such_command",
        "folder_repos",
        "browse_files",
        "checkout_folder",
    ] {
        assert_eq!(scope(cmd), Refuse, "{cmd}");
        assert_eq!(
            go(&w, cmd, json!({ "project": w.a })).unwrap_err(),
            format!("{cmd} is not open to people invited to a chat.")
        );
    }
}

#[test]
fn open_image_and_list_commands_need_no_project() {
    let w = world();
    for cmd in [
        "whoami",
        "app_version",
        "queue_image",
        "list_chats",
        "list_projects",
        "list_all_queue",
    ] {
        assert_eq!(go(&w, cmd, json!({})), Ok(()), "{cmd}");
    }
}

#[test]
fn a_chat_command_reaches_only_the_guests_own_open_chats() {
    let w = world();
    assert_eq!(go(&w, "chat_messages", json!({ "chat": w.chat })), Ok(()));
    let other = shared::new_chat(&w.c, "About B", false, std::slice::from_ref(&w.b))
        .unwrap()
        .id;
    assert_eq!(
        go(&w, "chat_messages", json!({ "chat": other })).unwrap_err(),
        OUTSIDE
    );
    assert_eq!(
        go(&w, "post_chat", json!({ "chat": other, "text": "hi" })).unwrap_err(),
        OUTSIDE
    );
    assert_eq!(
        go(&w, "post_chat", json!({ "text": "hi" })).unwrap_err(),
        OUTSIDE
    );
    shared::end_chat(&w.c, w.chat).unwrap();
    assert_eq!(
        go(&w, "chat_messages", json!({ "chat": w.chat })).unwrap_err(),
        OUTSIDE
    );
}

#[test]
fn a_project_command_reaches_only_projects_in_the_guests_chats() {
    let w = world();
    assert_eq!(go(&w, "list_queue", json!({ "project": w.a })), Ok(()));
    assert_eq!(
        go(&w, "list_queue", json!({ "project": w.a, "chat": w.chat })),
        Ok(())
    );
    assert_eq!(
        go(&w, "list_queue", json!({ "project": w.b })).unwrap_err(),
        OUTSIDE
    );
    assert_eq!(
        go(&w, "list_queue", json!({ "project": w.b, "chat": w.chat })).unwrap_err(),
        OUTSIDE
    );
    assert_eq!(go(&w, "list_queue", json!({})).unwrap_err(), OUTSIDE);
    // A chat the guest is not in gives nothing, even about a project they may read elsewhere.
    let other = shared::new_chat(&w.c, "Also A", false, std::slice::from_ref(&w.a))
        .unwrap()
        .id;
    assert_eq!(
        go(&w, "list_queue", json!({ "project": w.a, "chat": other })).unwrap_err(),
        OUTSIDE
    );
}

#[test]
fn a_project_taken_out_of_the_chat_is_refused_at_the_next_call() {
    let w = world();
    assert_eq!(go(&w, "project_metrics", json!({ "project": w.a })), Ok(()));
    shared::set_chat_context(&w.c, w.chat, false, std::slice::from_ref(&w.b)).unwrap();
    assert_eq!(
        go(&w, "project_metrics", json!({ "project": w.a })).unwrap_err(),
        OUTSIDE
    );
    assert_eq!(go(&w, "project_metrics", json!({ "project": w.b })), Ok(()));
    shared::remove_invite(&w.c, w.chat, DANIEL).unwrap();
    assert_eq!(
        go(&w, "project_metrics", json!({ "project": w.b })).unwrap_err(),
        OUTSIDE
    );
}

#[test]
fn an_all_chat_lets_its_guest_read_every_project_including_one_added_later() {
    let w = world();
    shared::set_chat_context(&w.c, w.chat, true, &[]).unwrap();
    let later = db::create_project(&w.c, "Later").unwrap().id;
    db::add_project_context(&w.c, &later, "/code/later").unwrap();
    for p in [&w.a, &w.b, &later] {
        assert_eq!(
            go(
                &w,
                "project_metrics",
                json!({ "project": p, "chat": w.chat })
            ),
            Ok(()),
            "{p}"
        );
    }
    assert_eq!(
        go(&w, "git_repo", json!({ "cwd": "/code/later/src" })),
        Ok(())
    );
    let mut list = json!([{ "id": w.a }, { "id": w.b }, { "id": later }]);
    filter(&w.c, DANIEL, "list_projects", &mut list).unwrap();
    assert_eq!(list.as_array().unwrap().len(), 3);
    // Turning All off goes back to the stored list.
    shared::set_chat_context(&w.c, w.chat, false, std::slice::from_ref(&w.a)).unwrap();
    assert_eq!(
        go(&w, "project_metrics", json!({ "project": later })).unwrap_err(),
        OUTSIDE
    );
    assert_eq!(
        go(&w, "git_repo", json!({ "cwd": "/code/later/src" })).unwrap_err(),
        OUTSIDE
    );
}

#[test]
fn an_item_command_reaches_only_items_of_projects_in_the_guests_chats() {
    let w = world();
    let mine = db::add_queue_item(&w.c, &w.a, "work", &[], "t", false)
        .unwrap()
        .id;
    let theirs = db::add_queue_item(&w.c, &w.b, "work", &[], "t", false)
        .unwrap()
        .id;
    assert_eq!(go(&w, "queue_brief", json!({ "id": mine })), Ok(()));
    assert_eq!(go(&w, "raw_prompt", json!({ "item_id": mine })), Ok(()));
    assert_eq!(
        go(&w, "queue_brief", json!({ "id": theirs })).unwrap_err(),
        OUTSIDE
    );
    assert_eq!(
        go(&w, "queue_brief", json!({ "id": 999 })).unwrap_err(),
        OUTSIDE
    );
    assert_eq!(
        go(&w, "queue_brief", json!({ "id": "1" })).unwrap_err(),
        OUTSIDE
    );
}

#[test]
fn a_session_command_reaches_only_sessions_of_projects_in_the_guests_chats() {
    let w = world();
    db::set_project_session(&w.c, &w.a, "linked", true).unwrap();
    db::set_project_session(&w.c, &w.b, "elsewhere", true).unwrap();
    let item = db::add_queue_item(&w.c, &w.a, "work", &[], "triager", false)
        .unwrap()
        .id;
    w.c.execute(
        "UPDATE queue_items SET worker_session_id = 'worker' WHERE id = ?1",
        [item],
    )
    .unwrap();
    w.c.execute(
        "INSERT INTO queue_usage (item_id, role, attempt, session, input, output, cache_read, cache_write, agent_secs) VALUES (?1, 'worker', 1, 'retry', 0, 0, 0, 0, 0)",
        [item],
    )
    .unwrap();
    for session in ["linked", "triager", "worker", "retry"] {
        assert_eq!(
            go(&w, "transcript_log", json!({ "session_id": session })),
            Ok(()),
            "{session}"
        );
    }
    assert_eq!(
        go(&w, "session_artifacts", json!({ "cwd": "linked" })),
        Ok(())
    );
    assert_eq!(
        go(&w, "transcript_log", json!({ "session_id": "elsewhere" })).unwrap_err(),
        OUTSIDE
    );
    assert_eq!(
        go(&w, "transcript_log", json!({ "session_id": "unknown" })).unwrap_err(),
        OUTSIDE
    );
    assert_eq!(go(&w, "transcript_log", json!({})).unwrap_err(), OUTSIDE);
    // A transcript named by path could be any file.
    for transcript in ["../x.jsonl", "/etc/passwd", "a..b"] {
        assert_eq!(
            go(
                &w,
                "transcript_log",
                json!({ "session_id": "linked", "transcript": transcript })
            )
            .unwrap_err(),
            OUTSIDE,
            "{transcript}"
        );
    }
    assert_eq!(
        go(
            &w,
            "transcript_log",
            json!({ "session_id": "linked", "transcript": "linked.jsonl" })
        ),
        Ok(())
    );
}

#[test]
fn a_folder_command_reaches_only_folders_of_projects_in_the_guests_chats_and_their_worktrees() {
    let w = world();
    assert_eq!(go(&w, "pull_requests", json!({ "cwd": "/code/a" })), Ok(()));
    assert_eq!(
        go(
            &w,
            "pull_request_diff",
            json!({ "cwd": "/code/a/sub", "number": 1 })
        ),
        Ok(())
    );
    assert_eq!(
        go(&w, "pull_requests", json!({ "cwd": "/code/b" })).unwrap_err(),
        OUTSIDE
    );
    assert_eq!(
        go(&w, "pull_requests", json!({ "cwd": "/code/a/../b" })).unwrap_err(),
        OUTSIDE
    );
    assert_eq!(
        go(&w, "pull_requests", json!({ "cwd": "code/a" })).unwrap_err(),
        OUTSIDE
    );
    assert_eq!(go(&w, "pull_requests", json!({})).unwrap_err(), OUTSIDE);
    // A working tree of the project's repositories, and one a queue item of the project was given.
    let with_tree = |f: Vec<String>| f.into_iter().chain(["/trees/a-1".to_string()]).collect();
    assert_eq!(
        check(
            &w.c,
            DANIEL,
            "git_repo",
            &json!({ "cwd": "/trees/a-1" }),
            with_tree
        ),
        Ok(())
    );
    let item = db::add_queue_item(&w.c, &w.a, "work", &[], "t", false)
        .unwrap()
        .id;
    w.c.execute(
        "UPDATE queue_items SET worktree = '/trees/a-2' WHERE id = ?1",
        [item],
    )
    .unwrap();
    assert_eq!(go(&w, "git_repo", json!({ "cwd": "/trees/a-2" })), Ok(()));
}

#[test]
fn inside_never_climbs_out_or_matches_an_empty_folder() {
    let folders = ["/code/a".to_string(), String::new()];
    assert!(inside("/code/a", &folders));
    assert!(inside("/code/a/b", &folders));
    assert!(!inside("/code/ab", &folders));
    assert!(!inside("/code/a/../b", &folders));
    assert!(!inside("/elsewhere", &folders));
    assert!(!inside("relative", &folders));
}

#[test]
fn context_folders_are_in_the_order_added() {
    let w = world();
    db::add_project_context(&w.c, &w.a, "/code/a2").unwrap();
    assert_eq!(
        context_folders(&w.c, &w.a).unwrap(),
        ["/code/a", "/code/a2"]
    );
    assert_eq!(item_project(&w.c, 999).unwrap(), None);
}

#[test]
fn a_list_keeps_only_what_the_guest_may_read() {
    let w = world();
    let other = shared::new_chat(&w.c, "About B", false, std::slice::from_ref(&w.b))
        .unwrap()
        .id;
    let mut chats =
        json!({ "chats": [{ "id": w.chat }, { "id": other }, { "id": "x" }], "sharing": true });
    filter(&w.c, DANIEL, "list_chats", &mut chats).unwrap();
    assert_eq!(
        chats,
        json!({ "chats": [{ "id": w.chat }], "sharing": true })
    );
    let mut bare = json!([{ "id": other }]);
    filter(&w.c, DANIEL, "list_chats", &mut bare).unwrap();
    assert_eq!(bare, json!([{ "id": other }]));
    let mut projects = json!([{ "id": w.a }, { "id": w.b }, {}]);
    filter(&w.c, DANIEL, "list_projects", &mut projects).unwrap();
    assert_eq!(projects, json!([{ "id": w.a }]));
    let mut items = json!([{ "project_id": w.b }, { "project_id": w.a }]);
    filter(&w.c, DANIEL, "list_all_queue", &mut items).unwrap();
    assert_eq!(items, json!([{ "project_id": w.a }]));
    // Any other answer is left as it is.
    let mut rows = json!([{ "id": w.b }]);
    filter(&w.c, DANIEL, "list_queue", &mut rows).unwrap();
    assert_eq!(rows, json!([{ "id": w.b }]));
    let mut one = json!({ "id": w.b });
    filter(&w.c, DANIEL, "list_projects", &mut one).unwrap();
    assert_eq!(one, json!({ "id": w.b }));
}
