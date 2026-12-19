use super::*;

#[test]
fn a_session_is_found_in_another_folder_than_its_projects_main_one() {
    let claude = std::env::temp_dir().join(format!("harness-session-dir-{}", std::process::id()));
    let id = "794235d1-a93c-4c81-a603-a59a6a9703b4";
    // The session started in /old, which the project no longer lists first.
    std::fs::create_dir_all(claude.join("projects/-old")).unwrap();
    std::fs::write(claude.join(format!("projects/-old/{id}.jsonl")), "").unwrap();
    let (found, missing) = (
        session_dir(&claude, "/new", id),
        session_dir(&claude, "/new", "other"),
    );
    std::fs::remove_dir_all(&claude).unwrap();
    assert_eq!(found, claude.join("projects/-old"));
    // With no transcript anywhere yet, the main folder's, where it will be written.
    assert_eq!(missing, claude.join("projects/-new"));
}

#[test]
fn list_shows_running_project_sessions_with_their_state() {
    let claude = sessions_folder("list");
    let got = listed(&claude);
    std::fs::remove_dir_all(&claude).unwrap();
    assert_eq!(
        got.keys().collect::<Vec<_>>(),
        ["asker", "cloud", "live", "near", "plain"]
    );

    let (live, question) = &got["live"];
    assert_eq!(question.as_deref(), Some("Shall I push?"));
    assert_eq!(
        live,
        &serde_json::json!({"pid": std::process::id(), "bridgeSessionId": "b1", "name": "live", "cwd": "/w", "sessionId": "S1",
        "tmuxSession": "proj", "tmuxPane": "%999901", "working": false, "asking": true, "asked": null, "blocked": "Waiting for your answer", "fable": true, "cold": null})
    );

    let (asker, question) = &got["asker"];
    assert_eq!(question.as_deref(), Some("Pick one?"));
    assert_eq!(
        (
            &asker["working"],
            &asker["asking"],
            &asker["fable"],
            &asker["tmuxSession"],
            &asker["tmuxPane"]
        ),
        (
            &serde_json::json!(false),
            &serde_json::json!(true),
            &serde_json::json!(false),
            &Value::Null,
            &Value::Null
        )
    );
    assert_eq!(
        asker["asked"],
        serde_json::json!({"time": "2026-01-02T00:00:00Z", "screen": false,
        "questions": [{"question": "Pick one?", "header": "Pick", "options": [{"label": "A", "description": ""}], "multiSelect": false}]})
    );
    assert_eq!(
        asker["cold"],
        serde_json::json!({"minutes": 120, "tokens": 150_000})
    );

    let (near, _) = &got["near"];
    assert_eq!(
        (&near["working"], &near["asking"], &near["tmuxSession"]),
        (
            &serde_json::json!(true),
            &serde_json::json!(false),
            &serde_json::json!(format!("{}-2", crate::tmux::ASSISTANT))
        )
    );

    // A cloud session has no Remote Control id, and this one no transcript yet.
    let (cloud, question) = &got["cloud"];
    assert_eq!(question, &None);
    assert_eq!(
        cloud,
        &serde_json::json!({"pid": std::process::id(), "bridgeSessionId": null, "name": "cloud", "cwd": "/c", "sessionId": "S2",
        "tmuxSession": format!("{}cloud-7", crate::tmux::PREFIX), "tmuxPane": "%999902", "working": false, "asking": false, "asked": null, "blocked": null, "fable": false, "cold": null})
    );

    // A tmux name with no pane part gives the session but no pane.
    let (plain, _) = &got["plain"];
    assert_eq!(
        (&plain["tmuxSession"], &plain["tmuxPane"]),
        (&serde_json::json!("proj"), &Value::Null)
    );
}

#[test]
fn list_without_a_sessions_folder_is_empty() {
    let claude = fresh_dir("list-none");
    let got = list(&claude, &claude.join("usage"));
    std::fs::remove_dir_all(&claude).unwrap();
    assert!(got.is_empty());
}

#[test]
fn blocked_reason_puts_a_question_then_a_failure_then_a_missing_report() {
    assert_eq!(blocked_reason(false, None, false, false), None);
    assert_eq!(
        blocked_reason(false, None, false, true).as_deref(),
        Some("Stopped without a report")
    );
    assert_eq!(
        blocked_reason(true, Some("server_error"), false, true).as_deref(),
        Some("Waiting for your answer")
    );
    assert_eq!(
        blocked_reason(false, Some("server_error"), false, true).as_deref(),
        Some("Stopped by an error (server error)")
    );
    assert_eq!(
        blocked_reason(false, Some("rate_limit"), false, true).as_deref(),
        Some("Stopped at its usage limit")
    );
}

#[test]
fn the_last_prompt_is_the_users_only_when_they_typed_it() {
    let dir = std::env::temp_dir().join(format!("harness-prompted-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("t.jsonl");
    let user = |content: serde_json::Value| serde_json::json!({"type": "user", "message": {"content": content}});
    let reply = serde_json::json!({"type": "assistant", "message": {"content": [{"type": "text", "text": "Done."}]}});
    let result =
        user(serde_json::json!([{"type": "tool_result", "tool_use_id": "t1", "content": "ok"}]));
    let queued = |prompt: &str| serde_json::json!({"type": "attachment", "attachment": {"type": "queued_command", "prompt": prompt}});
    let prompted = |lines: &[serde_json::Value]| {
        std::fs::write(
            &path,
            lines
                .iter()
                .map(|l| l.to_string() + "\n")
                .collect::<String>(),
        )
        .unwrap();
        user_prompted_last(&path)
    };
    let brief = user(serde_json::json!("\u{1f434} Item number: 1"));
    let typed = user(serde_json::json!([{"type": "text", "text": "shut down colima"}]));
    let reminder = user(serde_json::json!("<system-reminder>x</system-reminder>"));
    assert!(
        !prompted(&[brief.clone(), reply.clone()]),
        "Harness wrote the brief"
    );
    assert!(
        prompted(&[
            brief.clone(),
            typed.clone(),
            reply.clone(),
            result.clone(),
            reply.clone()
        ]),
        "a tool result is not a prompt"
    );
    assert!(
        prompted(&[brief.clone(), typed.clone(), reminder, reply.clone()]),
        "a system reminder is not a prompt"
    );
    assert!(!prompted(&[
        typed.clone(),
        reply.clone(),
        user(serde_json::json!("\u{1f434} Checks failed.")),
        reply.clone()
    ]));
    assert!(
        prompted(&[
            brief.clone(),
            reply.clone(),
            queued("lets leave it installed"),
            reply.clone()
        ]),
        "typed while it worked"
    );
    assert!(!prompted(&[result, reply]), "no prompt at all");
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(!user_prompted_last(&path), "no transcript");
}
