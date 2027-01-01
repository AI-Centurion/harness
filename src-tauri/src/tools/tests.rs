use super::*;

#[test]
fn task_number_takes_a_positive_integer_only() {
    assert_eq!(task_number(&json!({ "task": 12 })), Ok(12));
    for bad in [json!({}), json!({ "task": "12" }), json!({ "task": 0 }), json!({ "task": -3 }), json!({ "task": 1.5 })] {
        assert!(task_number(&bad).is_err(), "{bad}");
    }
}

#[test]
fn status_takes_a_known_state_and_the_states_it_comes_from() {
    assert_eq!(status(&json!({ "status": "hold" })), Ok(("hold", &["queued"][..])));
    assert_eq!(status(&json!({ "status": "queued" })), Ok(("queued", &["hold", "checks"][..])));
    assert_eq!(status(&json!({ "status": "done" })), Ok(("done", &["checks"][..])));
    assert_eq!(status(&json!({ "status": "failed" })), Ok(("failed", &["checks"][..])));
    for bad in [json!({}), json!({ "status": "working" }), json!({ "status": "Hold" }), json!({ "status": true })] {
        assert_eq!(status(&bad), Err("status must be one of hold, queued, done, failed.".into()), "{bad}");
    }
}

#[test]
fn an_unknown_tool_is_named_in_the_error() {
    assert_eq!(no_such_tool("delete_everything"), "There is no tool named delete_everything.");
}

#[test]
fn blocking_gives_back_the_answer_or_the_error_of_the_work_it_runs() {
    assert_eq!(tauri::async_runtime::block_on(blocking(|| Ok(7))), Ok(7));
    assert_eq!(tauri::async_runtime::block_on(blocking(|| Err::<u8, _>("gh failed".to_string()))), Err("gh failed".to_string()));
}

#[test]
fn refuse_edit_lets_through_only_a_task_no_worker_has_taken() {
    for state in ["queued", "hold", "clarify"] {
        assert_eq!(refuse_edit(12, state), Ok(()), "{state}");
    }
    assert_eq!(refuse_edit(12, "working"), Err("Task 12 is working: a worker has taken it, so its text can't change. Add a note instead.".into()));
    assert_eq!(refuse_edit(12, "checks"), Err("Task 12 is checks: a worker has taken it, so its text can't change. Add a note instead.".into()));
    assert_eq!(refuse_edit(12, "triaging"), Err("Task 12 is triaging: its brief is being written from its text. Edit it once it is queued.".into()));
    for state in ["failed", "work_failed", "stopped", "review"] {
        assert_eq!(
            refuse_edit(12, state),
            Err(format!("Task 12 is {state}: only a queued, held or clarify task's text can change. Add a note instead.")),
        );
    }
}

#[test]
fn edited_reply_says_the_task_is_triaged_again_and_where_it_goes() {
    assert_eq!(edited_reply(12, "hold"), "Task 12 has its new text and is being triaged again; it goes back on hold after.");
    assert_eq!(edited_reply(12, "queued"), "Task 12 has its new text and is being triaged again.");
    assert_eq!(edited_reply(12, "clarify"), "Task 12 has its new text and is being triaged again.");
}

#[test]
fn status_command_holds_unholds_moves_out_of_checks_or_does_nothing() {
    let (queued, held, checks) = (&["queued"][..], &["hold", "checks"][..], &["checks"][..]);
    assert_eq!(status_command(3, "queued", "hold", queued), Ok(Some("hold_queue_item")));
    assert_eq!(status_command(3, "hold", "queued", held), Ok(Some("unhold_queue_item")));
    assert_eq!(status_command(3, "checks", "queued", held), Ok(Some("leave_checks")));
    assert_eq!(status_command(3, "checks", "done", checks), Ok(Some("leave_checks")));
    assert_eq!(status_command(3, "checks", "failed", checks), Ok(Some("leave_checks")));
    assert_eq!(status_command(3, "hold", "hold", queued), Ok(None));
    assert_eq!(status_command(3, "queued", "queued", held), Ok(None));
    assert_eq!(
        status_command(3, "working", "hold", queued),
        Err("Task 3 is working: only a queued task can be set to hold.".into()),
    );
    assert_eq!(
        status_command(3, "working", "queued", held),
        Err("Task 3 is working: only a hold or checks task can be set to queued.".into()),
    );
    for to in ["done", "failed"] {
        assert_eq!(
            status_command(3, "working", to, checks),
            Err(format!("Task 3 is working: only a checks task can be set to {to}.")),
        );
    }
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

#[test]
fn the_chat_route_serves_only_the_chat_tools() {
    let (name, tools) = served(Scope::Chat(1));
    let names: Vec<&str> = tools.iter().map(|t| t.name).collect();
    assert_eq!(
        (name, names),
        (
            "harness_chat",
            vec!["list_chat_projects", "search_tickets", "read_transcript", "list_pull_requests", "read_pull_request", "summarise_pane", "search_pane", "set_view"]
        )
    );
    assert_eq!(served(Scope::Owner).0, "harness");
    assert!(chat_allowed().starts_with("mcp__harness_chat__list_chat_projects,mcp__harness_chat__search_tickets,"));
    assert!(!chat_allowed().contains("add_task"));
}

#[test]
fn a_chat_token_stands_for_its_own_chat_only() {
    let chats = HashMap::from([("a1".to_string(), 1), ("b2".to_string(), 2)]);
    assert_eq!(chat_for(&chats, "a1"), Some(1));
    assert_eq!(chat_for(&chats, "b2"), Some(2));
    assert_eq!(chat_for(&chats, "a2"), None);
    assert_eq!(chat_for(&chats, ""), None);
    assert_eq!(chat_for(&HashMap::from([(String::new(), 3)]), ""), None);
}

#[test]
fn a_config_names_its_route_and_token() {
    let c: Value = serde_json::from_str(&config(5, "harness_chat", "chat", "t")).unwrap();
    assert_eq!(c["mcpServers"]["harness_chat"]["url"], "http://127.0.0.1:5/chat");
    assert_eq!(c["mcpServers"]["harness_chat"]["headers"]["Authorization"], "Bearer t");
}

#[test]
fn a_label_is_ready_when_made_or_already_there_and_any_other_failure_stops_the_filing() {
    assert_eq!(label_ready("triage", Ok(String::new())), Ok(()));
    assert_eq!(label_ready("triage", Err("label with name \"triage\" already exists; use `--force` to update its color and description".into())), Ok(()));
    assert_eq!(label_ready("bug", Err("HTTP 403: Resource not accessible".into())), Err("Could not make the bug label: HTTP 403: Resource not accessible".into()));
}

#[test]
fn an_issue_kind_sets_the_bug_or_feature_request_label_and_nothing_else_passes() {
    assert_eq!(kind_label(&json!({ "kind": "bug" })), Ok("bug"));
    assert_eq!(kind_label(&json!({ "kind": "feature" })), Ok("feature-request"));
    for bad in [json!({}), json!({ "kind": "Bug" }), json!({ "kind": "feature-request" }), json!({ "kind": 1 })] {
        assert_eq!(kind_label(&bad), Err("kind must be bug or feature.".into()), "{bad}");
    }
}

#[test]
fn the_file_issue_schema_lists_the_kinds_it_takes_and_images_as_an_optional_list_of_paths() {
    let t = TOOLS.iter().find(|t| t.name == "file_issue").unwrap();
    let s = schema(t);
    assert_eq!(s["inputSchema"]["properties"]["kind"]["enum"], json!(["feature", "bug"]));
    assert_eq!(s["inputSchema"]["required"], json!(["kind", "title", "body"]));
    assert!(s["inputSchema"]["properties"]["title"].get("enum").is_none());
    assert_eq!(s["inputSchema"]["properties"]["images"]["items"], json!({ "type": "string" }));
}

#[test]
fn github_repo_takes_owner_slash_name_only() {
    assert_eq!(github_repo(&json!({ "repository": "  octo/hello.world " })), Ok("octo/hello.world"));
    for bad in ["https://github.com/octo/hello", "git@github.com:octo/hello.git", "octo:hello", "octo", "octo/hello/more", "-octo/hello"] {
        assert_eq!(github_repo(&json!({ "repository": bad })), Err(format!("Give the repository as owner/name, not \"{bad}\".")), "{bad}");
    }
    assert_eq!(github_repo(&json!({})), Err("repository is missing.".into()));
    assert_eq!(github_repo(&json!({ "repository": format!("o/{}", "n".repeat(199)) })), Err("repository is longer than 200 bytes.".into()));
}

#[test]
fn every_conversation_may_call_choose_rules_without_being_asked_in_the_terminal() {
    assert!(allowed().split(',').any(|t| t == "mcp__harness__choose_rules"));
    assert!(names().contains(&"mcp__harness__choose_rules".to_string()));
    let tool = TOOLS.iter().find(|t| t.name == "choose_rules").unwrap();
    assert!(tool.description.contains("only after the user has explicitly agreed"));
    let s = schema(tool);
    assert_eq!(s["inputSchema"]["required"], json!(["choice"]));
    assert_eq!(s["inputSchema"]["properties"]["choice"]["enum"], json!(["default", "keep", "save", "restore"]));
}
