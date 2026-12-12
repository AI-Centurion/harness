use super::*;

#[test]
fn task_number_takes_a_positive_integer_only() {
    assert_eq!(task_number(&json!({ "task": 12 })), Ok(12));
    for bad in [json!({}), json!({ "task": "12" }), json!({ "task": 0 }), json!({ "task": -3 }), json!({ "task": 1.5 })] {
        assert!(task_number(&bad).is_err(), "{bad}");
    }
}

#[test]
fn status_takes_hold_or_queued_and_the_state_it_comes_from() {
    assert_eq!(status(&json!({ "status": "hold" })), Ok(("hold", "queued")));
    assert_eq!(status(&json!({ "status": "queued" })), Ok(("queued", "hold")));
    for bad in [json!({}), json!({ "status": "working" }), json!({ "status": "Hold" }), json!({ "status": true })] {
        assert!(status(&bad).is_err(), "{bad}");
    }
}

#[test]
fn an_unknown_tool_is_named_in_the_error() {
    assert_eq!(no_such_tool("delete_everything"), "There is no tool named delete_everything.");
}

#[test]
fn refuse_move_keeps_a_task_out_of_its_own_project_and_away_from_workers() {
    let to = db::create_project(&db::open(":memory:").unwrap(), "Beta").unwrap();
    assert_eq!(refuse_move(7, "queued", &to.id, &to), Err("Task 7 is already in Beta.".into()));
    assert_eq!(refuse_move(7, "working", &to.id, &to), Err("Task 7 is already in Beta.".into()));
    assert_eq!(refuse_move(7, "queued", "other", &to), Ok(()));
    assert_eq!(refuse_move(7, "hold", "other", &to), Ok(()));
    for state in ["triaging", "working", "checks", "failed", "proposed"] {
        assert_eq!(
            refuse_move(7, state, "other", &to),
            Err(format!("Task 7 is {state}: only a queued or held task can be moved.")),
        );
    }
}

#[test]
fn status_command_holds_unholds_or_does_nothing() {
    assert_eq!(status_command(3, "queued", "hold", "queued"), Ok(Some("hold_queue_item")));
    assert_eq!(status_command(3, "hold", "queued", "hold"), Ok(Some("unhold_queue_item")));
    assert_eq!(status_command(3, "hold", "hold", "queued"), Ok(None));
    assert_eq!(status_command(3, "queued", "queued", "hold"), Ok(None));
    assert_eq!(
        status_command(3, "working", "hold", "queued"),
        Err("Task 3 is working: only a queued task can be set to hold.".into()),
    );
    assert_eq!(
        status_command(3, "working", "queued", "hold"),
        Err("Task 3 is working: only a hold task can be set to queued.".into()),
    );
}

#[test]
fn names_folder_takes_paths_and_plain_names_and_leaves_owner_name_to_github() {
    for folder in ["/Users/me/code/app", "/", "app", "my app"] {
        assert!(names_folder(folder), "{folder}");
    }
    for repo in ["owner/name", "owner/name/extra", "github.com/owner/name"] {
        assert!(!names_folder(repo), "{repo}");
    }
}

#[test]
fn replies_say_what_was_done() {
    assert_eq!(paused_reply(true), "Paused the queue.");
    assert_eq!(paused_reply(false), "Resumed the queue.");
    assert_eq!(production_reply(true), "Set to production quality.");
    assert_eq!(production_reply(false), "Set to prototype.");
    assert_eq!(send_text_command("add_task"), ("add_queue_item", "Added to the queue."));
    assert_eq!(send_text_command("start_conversation"), ("start_conversation", "Started the conversation."));
}

#[test]
fn previous_reads_back_the_port_and_token_start_wrote() {
    let config = json!({ "mcpServers": { (SERVER): {
        "type": "http", "url": "http://127.0.0.1:4321/mcp", "headers": { "Authorization": "Bearer abc" },
    }}});
    assert_eq!(previous(&config.to_string()), Some((4321, "abc".into())));
    assert_eq!(previous("not json"), None);
    assert_eq!(previous(&json!({ "mcpServers": { (SERVER): { "url": "http://example.com:1/mcp", "headers": { "Authorization": "Bearer abc" } } } }).to_string()), None);
    assert_eq!(previous(&json!({ "mcpServers": { (SERVER): { "url": "http://127.0.0.1:1/mcp", "headers": { "Authorization": "Bearer " } } } }).to_string()), None);
}
