use super::*;
use rusqlite::params;

const REFUSED: &str = "That is not in this chat's projects.";

/// Projects A (folder /code/a) and B (folder /code/b), and a chat about A.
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
    World { c, a, b, chat }
}

fn item(w: &World, project: &str, text: &str) -> i64 {
    db::add_queue_item(&w.c, project, text, &[], "t", false)
        .unwrap()
        .id
}

fn same(f: Vec<String>) -> Vec<String> {
    f
}

#[test]
fn a_pane_outside_the_chats_projects_is_refused() {
    let w = world();
    let mine = item(&w, &w.a, "mine");
    let theirs = item(&w, &w.b, "theirs");
    let go = |kind: &str, key: &str| in_chat(&w.c, w.chat, kind, key, &same);
    assert_eq!(go("project", &w.a), Ok(()));
    assert_eq!(go("metrics", &w.a), Ok(()));
    assert_eq!(go("brief", &mine.to_string()), Ok(()));
    assert_eq!(go("archived", &mine.to_string()), Ok(()));
    assert_eq!(go("pr", "/code/a#4"), Ok(()));
    assert_eq!(go("project", &w.b).unwrap_err(), REFUSED);
    assert_eq!(go("metrics", &w.b).unwrap_err(), REFUSED);
    assert_eq!(go("brief", &theirs.to_string()).unwrap_err(), REFUSED);
    assert_eq!(go("archived", "999").unwrap_err(), REFUSED);
    assert_eq!(go("brief", "x").unwrap_err(), REFUSED);
    assert_eq!(go("pr", "/code/b#4").unwrap_err(), REFUSED);
    assert_eq!(go("pr", "/code/a/../b#4").unwrap_err(), REFUSED);
    assert_eq!(go("pr", "/code/a").unwrap_err(), REFUSED);
    assert_eq!(
        go("log", "s").unwrap_err(),
        "log is not a pane you can read or show."
    );
    // A working tree of the chat's repositories is the project's.
    let tree = |f: Vec<String>| f.into_iter().chain(["/trees/a-1".to_string()]).collect();
    assert_eq!(in_chat(&w.c, w.chat, "pr", "/trees/a-1#4", &tree), Ok(()));
}

#[test]
fn a_project_taken_out_of_the_chat_is_out_of_reach_at_once() {
    let w = world();
    assert_eq!(in_chat(&w.c, w.chat, "metrics", &w.a, &same), Ok(()));
    shared::set_chat_context(&w.c, w.chat, false, std::slice::from_ref(&w.b)).unwrap();
    assert_eq!(
        in_chat(&w.c, w.chat, "metrics", &w.a, &same).unwrap_err(),
        REFUSED
    );
    shared::end_chat(&w.c, w.chat).unwrap();
    assert!(in_chat(&w.c, w.chat, "metrics", &w.b, &same)
        .unwrap_err()
        .contains("ended"));
}

#[test]
fn an_all_chat_reads_every_project_including_one_added_later_until_all_is_turned_off() {
    let w = world();
    shared::set_chat_context(&w.c, w.chat, true, &[]).unwrap();
    assert_eq!(in_chat(&w.c, w.chat, "metrics", &w.b, &same), Ok(()));
    let later = db::create_project(&w.c, "Later").unwrap().id;
    let task = item(&w, &later, "new work");
    assert_eq!(
        in_chat(&w.c, w.chat, "brief", &task.to_string(), &same),
        Ok(())
    );
    assert_eq!(in_chat(&w.c, w.chat, "pr", "/code/b#4", &same), Ok(()));
    assert!(list_chat_projects(&w.c, w.chat)
        .unwrap()
        .contains(&format!("Later ({later})")));
    assert_eq!(
        search_tickets(&w.c, w.chat, "new work", &|_| String::new()).unwrap(),
        format!("#{task} in {later}, triaging: new work")
    );
    shared::set_chat_context(&w.c, w.chat, false, std::slice::from_ref(&w.a)).unwrap();
    assert_eq!(
        in_chat(&w.c, w.chat, "metrics", &later, &same).unwrap_err(),
        REFUSED
    );
    assert_eq!(in_chat(&w.c, w.chat, "metrics", &w.a, &same), Ok(()));
}

#[test]
fn the_chat_lists_only_its_own_projects() {
    let w = world();
    assert_eq!(
        list_chat_projects(&w.c, w.chat).unwrap(),
        format!("A ({}): /code/a", w.a)
    );
    let c = db::create_project(&w.c, "C").unwrap().id;
    shared::set_chat_context(&w.c, w.chat, false, &[c.clone()]).unwrap();
    assert_eq!(
        list_chat_projects(&w.c, w.chat).unwrap(),
        format!("C ({c}): no folders")
    );
    shared::set_chat_context(&w.c, w.chat, false, &[]).unwrap();
    assert_eq!(
        list_chat_projects(&w.c, w.chat).unwrap(),
        "This chat has no projects."
    );
}

#[test]
fn search_finds_tasks_of_the_chats_projects_only_newest_first() {
    let w = world();
    let old = item(&w, &w.a, "Dark mode for the sidebar");
    item(&w, &w.b, "Dark mode for the queue");
    let archived = item(&w, &w.a, "Dark mode, take two");
    db::archive_queue_item(&w.c, archived, false).unwrap();
    let by_brief = item(&w, &w.a, "Colours");
    w.c.execute(
        "UPDATE queue_items SET worker_report = 'done' WHERE id = ?1",
        params![old],
    )
    .unwrap();
    let brief = |id: i64| {
        if id == by_brief {
            "Make it DARK".to_string()
        } else {
            String::new()
        }
    };
    let found = search_tickets(&w.c, w.chat, "dark", &brief).unwrap();
    assert_eq!(
        found,
        format!(
            "#{by_brief} in {a}, triaging: Colours\n#{archived} in {a}, archived: Dark mode, take two\n#{old} in {a}, triaging: Dark mode for the sidebar",
            a = w.a
        )
    );
    assert_eq!(
        search_tickets(&w.c, w.chat, "nothing like it", &brief).unwrap(),
        "No task holds those words."
    );
}

#[test]
fn search_gives_at_most_the_cap() {
    let w = world();
    for _ in 0..MAX_FOUND + 2 {
        item(&w, &w.a, "same");
    }
    assert_eq!(
        search_tickets(&w.c, w.chat, "same", &|_| String::new())
            .unwrap()
            .lines()
            .count(),
        MAX_FOUND
    );
}

#[test]
fn a_transcript_is_read_only_for_a_task_of_the_chats_projects_with_a_worker() {
    let w = world();
    let mine = item(&w, &w.a, "mine");
    let theirs = item(&w, &w.b, "theirs");
    assert_eq!(
        worker_session(&w.c, w.chat, None).unwrap_err(),
        "task is missing."
    );
    assert_eq!(
        worker_session(&w.c, w.chat, Some(theirs)).unwrap_err(),
        REFUSED
    );
    assert_eq!(
        worker_session(&w.c, w.chat, Some(mine)).unwrap_err(),
        format!("Task {mine} has no worker conversation.")
    );
    w.c.execute(
        "UPDATE queue_items SET worker_session_id = '' WHERE id = ?1",
        params![mine],
    )
    .unwrap();
    assert!(worker_session(&w.c, w.chat, Some(mine)).is_err());
    w.c.execute(
        "UPDATE queue_items SET worker_session_id = 'abc' WHERE id = ?1",
        params![mine],
    )
    .unwrap();
    assert_eq!(worker_session(&w.c, w.chat, Some(mine)).unwrap(), "abc");
}

#[test]
fn pull_requests_are_listed_only_for_the_chats_projects() {
    let w = world();
    assert_eq!(project_folders(&w.c, w.chat, &w.a).unwrap(), ["/code/a"]);
    assert_eq!(project_folders(&w.c, w.chat, &w.b).unwrap_err(), REFUSED);
}

#[test]
fn each_pull_request_is_a_line_under_its_folder() {
    let prs = serde_json::json!([{ "number": 4, "state": "OPEN", "title": "Dark mode" }, { "number": 5 }]);
    assert_eq!(
        pr_lines("/code/a", &prs),
        ["/code/a #4, OPEN: Dark mode", "/code/a #5, : "]
    );
    assert!(pr_lines("/code/a", &Value::Null).is_empty());
}

#[test]
fn search_lines_gives_each_match_with_its_number() {
    assert_eq!(
        search_lines("one\nTwo\nthree two", "two"),
        "2: Two\n3: three two"
    );
    assert_eq!(search_lines("one", "two"), "No line holds those words.");
}
