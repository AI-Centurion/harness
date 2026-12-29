use super::*;

/// A database brought up to just before the migration containing `marker`.
pub(super) fn migrated_until(marker: &str) -> Connection {
    let conn = Connection::open_in_memory().unwrap();
    let before = MIGRATIONS.iter().position(|sql| sql.contains(marker)).unwrap();
    for sql in &MIGRATIONS[..before] {
        conn.execute_batch(sql).unwrap();
    }
    conn.pragma_update(None, "user_version", before as i64).unwrap();
    conn
}

#[test]
fn the_one_chat_there_was_becomes_chat_1_with_its_votes_and_without_its_delivery_lines() {
    let mut conn = migrated_until("CREATE TABLE chats (");
    conn.execute_batch(
        "INSERT INTO invites (login, name, added_at) VALUES ('dan', 'Dan', '09:00');
         INSERT INTO chat_deliveries (id, kind, key, name, by_name, entries, last_time, text, at)
             VALUES (4, 'log', 's1', 'Queue jump', 'Will', 3, '10:48', 'log', '10:49');
         INSERT INTO chat_messages (id, author, name, text, at, kind, delivery_id) VALUES
             (1, 'owner', 'Will', '', '10:49', 'delivery', 4),
             (2, 'dan', 'Dan', 'hello', '10:50', 'message', NULL),
             (3, 'owner', 'Will', '', '10:51', 'withdrawn', 4);
         INSERT INTO chat_votes (id, message_id, question, choices, started_by, name, owner_name, ends_at)
             VALUES (5, 2, 'hello', '[\"Yes\",\"No\"]', 'dan', 'Dan', 'Will', '2999-01-01T00:00:00.000Z');",
    )
    .unwrap();
    migrate(&mut conn).unwrap();
    let chats = shared::chats(&conn).unwrap();
    assert_eq!(chats.iter().map(|c| (c.id, c.title.as_str())).collect::<Vec<_>>(), [(1, "Chat")]);
    assert!(chats[0].projects.is_empty());
    assert_eq!(shared::chat(&conn, 1).unwrap().iter().map(|m| m.text.as_str()).collect::<Vec<_>>(), ["hello"]);
    let tables: i64 = conn.query_row("SELECT COUNT(*) FROM sqlite_master WHERE name = 'chat_deliveries'", [], |r| r.get(0)).unwrap();
    assert_eq!(tables, 0);
    assert_eq!(shared::open_votes(&conn, 1).unwrap().iter().map(|v| v.id).collect::<Vec<_>>(), [5]);
}

#[test]
fn tailnet_devices_invites_and_push_subscriptions_go_and_the_sharing_switch_stays() {
    let mut conn = migrated_until("CREATE TABLE devices (");
    conn.execute_batch(
        "INSERT INTO chats (id, title, created_at) VALUES (1, 'Chat', '09:00');
         INSERT INTO invites (chat_id, login, name, added_at) VALUES (1, 'dan@example.com', 'Dan', '09:00');
         INSERT INTO push_subscriptions (endpoint, p256dh, auth, label, added_at) VALUES ('e', 'p', 'a', 'l', '09:00');
         INSERT INTO settings (key, value) VALUES ('tailnet_sharing', 'false'), ('remote_token', 'abc');",
    )
    .unwrap();
    migrate(&mut conn).unwrap();
    assert!(shared::invites(&conn, 1).unwrap().is_empty());
    assert!(shared::devices(&conn).unwrap().is_empty());
    let count = |sql: &str| conn.query_row(sql, [], |r| r.get::<_, i64>(0)).unwrap();
    assert_eq!(count("SELECT COUNT(*) FROM push_subscriptions"), 0);
    assert_eq!(count("SELECT COUNT(*) FROM sqlite_master WHERE name IN ('paired_devices', 'device_access')"), 0);
    assert_eq!(get_setting(&conn, "sharing").unwrap().as_deref(), Some("false"));
    assert_eq!(get_setting(&conn, "remote_token").unwrap(), None);
}

#[test]
fn an_empty_chat_from_before_is_not_kept() {
    let mut conn = migrated_until("CREATE TABLE chats (");
    migrate(&mut conn).unwrap();
    assert!(shared::chats(&conn).unwrap().is_empty());
}

#[test]
fn a_deleted_projects_queue_items_stay_archived_as_discarded() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let id = add_untriaged_item(&conn, &p.id, "One").unwrap();
    delete_project(&conn, &p.id).unwrap();
    let projects: i64 = conn.query_row("SELECT COUNT(*) FROM projects WHERE id = ?1", [&p.id], |r| r.get(0)).unwrap();
    assert_eq!(projects, 0);
    let item = archived_item(&conn, id).unwrap();
    assert_eq!((item.project_id.as_str(), item.deleted), (p.id.as_str(), true));
}

/// Every column of queue item `id`, in the table's order.
fn stored_row(conn: &Connection, id: i64) -> Vec<rusqlite::types::Value> {
    conn.query_row("SELECT * FROM queue_items WHERE id = ?1", [id], |r| (0..r.as_ref().column_count()).map(|i| r.get(i)).collect())
        .unwrap()
}

#[test]
fn queue_items_lose_their_foreign_key_and_keep_their_rows_and_triggers() {
    let mut conn = migrated_until("CREATE TABLE queue_items_new");
    // Written by hand: today's `create_project` and `add_untriaged_item` fill columns these old tables lack.
    conn.execute("INSERT INTO projects (id, name, archived, created_at, updated_at) VALUES ('p', 'p', 0, 'c', 'u')", []).unwrap();
    conn.execute(
        "INSERT INTO queue_items (project_id, position, state, text, images, agent_written, agent_name, paused, created_at, updated_at)
         VALUES ('p', 1, 'queued', 'One', '[]', 1, 'odd-yak', 1, 'c', 'u')",
        [],
    )
    .unwrap();
    let id = conn.last_insert_rowid();
    // The row as stored, since later migrations add columns `read_item` already reads: they must follow these unchanged.
    let before = stored_row(&conn, id);
    migrate(&mut conn).unwrap();
    assert_eq!(stored_row(&conn, id)[..before.len()], before);
    let sql: String = conn.query_row("SELECT sql FROM sqlite_master WHERE name = 'queue_items'", [], |r| r.get(0)).unwrap();
    assert!(!sql.contains("REFERENCES"));
    let triggers: Vec<String> = conn
        .prepare("SELECT name FROM sqlite_master WHERE type = 'trigger' AND tbl_name = 'queue_items' ORDER BY name")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(triggers, [
            "queue_events_archived",
            "queue_events_created",
            "queue_events_state",
            "queue_item_branches_added",
            "queue_item_branches_changed",
            "queue_item_branches_deleted",
            "queue_items_archived",
            "queue_items_group"
        ]);
}

#[test]
fn a_direct_messages_tab_from_before_replies_to_the_conversation_unless_an_older_one_is_open() {
    let mut conn = migrated_until("UPDATE slack_threads SET reply_to = 'channel' WHERE direct = 1");
    conn.execute_batch(
        "INSERT INTO slack_threads (id, channel, channel_name, thread_ts, reply_to, in_thread, direct, permalink, created_at, ended_at) VALUES
             (1, 'D1', 'ann', '1.0', 'thread', 0, 1, '', '', NULL),
             (2, 'D1', 'ann', '2.0', 'thread', 0, 1, '', '', NULL),
             (3, 'D2', 'bob', '3.0', 'thread', 0, 1, '', '', '10:00'),
             (4, 'C1', '#general', '4.0', 'thread', 0, 0, '', '', NULL);",
    )
    .unwrap();
    migrate(&mut conn).unwrap();
    let reply_to = |id: i64| slack_thread(&conn, id).unwrap().reply_to;
    assert_eq!([reply_to(1), reply_to(2), reply_to(3), reply_to(4)], [REPLY_CHANNEL, REPLY_THREAD, REPLY_CHANNEL, REPLY_THREAD]);
}

#[test]
fn a_direct_messages_tab_from_before_stays_its_main_tab_and_its_others_from_thread_replies_answer_in_their_thread() {
    let mut conn = migrated_until("slack_threads_new");
    conn.execute_batch(
        "INSERT INTO slack_threads (id, channel, channel_name, thread_ts, reply_to, in_thread, direct, permalink, created_at, ended_at, unread) VALUES
             (1, 'D1', 'ann', '1.0', 'channel', 1, 1, '', '', '09:00', 0),
             (2, 'D1', 'ann', '2.0', 'channel', 1, 1, '', '', NULL, 3),
             (3, 'D1', 'ann', '3.0', 'thread', 1, 1, '', '', NULL, 0),
             (4, 'D2', 'bob', '4.0', 'channel', 1, 1, '', '', '10:00', 0),
             (5, 'C1', '#general', '5.0', 'thread', 1, 0, '', '', NULL, 0);
         INSERT INTO slack_messages (thread_id, ts, user, name, text, mention) VALUES (2, '2.1', 'U2', 'ann', 'hi', 1);",
    )
    .unwrap();
    migrate(&mut conn).unwrap();
    let tab = |id: i64| slack_thread(&conn, id).unwrap();
    let place = |id: i64| (tab(id).in_thread, tab(id).reply_to);
    assert_eq!(place(1), (true, REPLY_THREAD.into()));
    assert_eq!(place(2), (false, REPLY_CHANNEL.into()));
    assert_eq!(place(3), (true, REPLY_THREAD.into()));
    assert_eq!(place(4), (false, REPLY_CHANNEL.into()));
    assert_eq!(place(5), (true, REPLY_THREAD.into()));
    assert_eq!((tab(2).unread, tab(2).mentions), (3, 1));
    assert_eq!(direct_slack_thread(&conn, "D1").unwrap().map(|t| t.id), Some(2));
    assert_eq!(direct_thread_slack_thread(&conn, "D1", "3.0").unwrap().map(|t| t.id), Some(3));
}

#[test]
fn the_hidden_slack_project_becomes_system_and_keeps_its_slack_conversations_marked() {
    let mut conn = migrated_until("UPDATE projects SET name = 'System'");
    conn.execute_batch(
        "INSERT INTO projects (id, name, archived, created_at, updated_at, position, hidden) VALUES
             ('h', 'Slack', 0, '', '', 0, 1), ('s', 'Slack', 0, '', '', 1, 0);
         INSERT INTO queue_items (id, project_id, position, state, kind, text, images, created_at, updated_at) VALUES
             (1, 'h', 0, 'talking', 'conversation', 'a', '[]', '', ''), (2, 'h', 1, 'talking', 'conversation', 'b', '[]', '', '');
         INSERT INTO slack_threads (id, channel, channel_name, thread_ts, reply_to, in_thread, direct, permalink, created_at, agent_item)
             VALUES (1, 'C1', '#general', '1.0', 'thread', 0, 0, '', '', 1);",
    )
    .unwrap();
    migrate(&mut conn).unwrap();
    assert_eq!(system_project(&conn).unwrap().id, "h");
    assert_eq!(project_name(&conn, "s"), "Slack");
    let role = |id: i64| conn.query_row("SELECT role FROM queue_items WHERE id = ?1", [id], |r| r.get::<_, Option<String>>(0)).unwrap();
    assert_eq!((role(1), role(2)), (Some(ROLE_SLACK.to_string()), None));
}

fn project_name(conn: &Connection, id: &str) -> String {
    conn.query_row("SELECT name FROM projects WHERE id = ?1", [id], |r| r.get(0)).unwrap()
}

#[test]
fn the_feature_requester_and_its_conversations_are_renamed_to_the_issue_reporter() {
    let mut conn = migrated_until("persona = 'issue-reporter'");
    conn.execute_batch(
        "INSERT INTO projects (id, name, archived, created_at, updated_at, position, hidden) VALUES ('s', 'System', 0, '', '', 0, 1);
         INSERT INTO queue_items (id, project_id, position, state, text, images, persona, role, created_at, updated_at) VALUES
             (1, 's', 0, 'talking', 't', '[]', 'feature-requester', 'feature-request', '', ''),
             (2, 's', 1, 'talking', 't', '[]', 'chat', 'slack', '', '');
         INSERT INTO settings (key, value) VALUES
             ('persona_store', '{\"personas\":[{\"name\":\"feature-requester\",\"role\":\"feature-requester\"}]}'),
             ('plugin_access', '{\"allowed\":{\"feature-requester\":[\"p\"]}}'),
             ('other', '\"feature-requester\"');",
    )
    .unwrap();
    migrate(&mut conn).unwrap();
    let rows = |sql: &str| conn.prepare(sql).unwrap().query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))).unwrap().map(Result::unwrap).collect::<Vec<_>>();
    assert_eq!(rows("SELECT persona, role FROM queue_items ORDER BY id"), [("issue-reporter".into(), "issue-report".into()), ("chat".into(), "slack".into())]);
    assert_eq!(get_setting(&conn, "persona_store").unwrap().as_deref(), Some(r#"{"personas":[{"name":"issue-reporter","role":"issue-reporter"}]}"#));
    assert_eq!(get_setting(&conn, "plugin_access").unwrap().as_deref(), Some(r#"{"allowed":{"issue-reporter":["p"]}}"#));
    assert_eq!(get_setting(&conn, "other").unwrap().as_deref(), Some(r#""feature-requester""#));
}

#[test]
fn an_item_waiting_to_be_added_goes_to_triage_and_an_archived_one_stays() {
    let mut conn = migrated_until("SET spawn_kind = 'added'");
    let p = create_project(&conn, "p").unwrap();
    let [waiting, archived] = ["Waiting", "Archived"].map(|text| {
        let id = add_untriaged_item(&conn, &p.id, text).unwrap();
        conn.execute("UPDATE queue_items SET state = 'proposed', spawn_kind = 'proposed' WHERE id = ?1", [id]).unwrap();
        id
    });
    archive_queue_item(&conn, archived, true).unwrap();
    migrate(&mut conn).unwrap();
    let item = queue_item(&conn, waiting).unwrap();
    assert_eq!((item.state.as_str(), item.spawn_kind.as_deref()), ("triaging", Some("added")));
    assert_eq!(untriaged(&conn).unwrap(), [waiting]);
    let item = archived_item(&conn, archived).unwrap();
    assert_eq!((item.state.as_str(), item.spawn_kind.as_deref()), ("proposed", Some("added")));
}

#[test]
fn recorded_branches_are_kept_and_the_lost_one_returns_only_to_the_conversation_that_had_it() {
    let earlier = |branch: &str| {
        let mut conn = migrated_until("CREATE TABLE queue_item_branches");
        conn.execute(
            "INSERT INTO queue_items (id, project_id, position, state, text, images, branch, created_at, updated_at)
             VALUES (1969, 'p', 1, 'talking', 'One', '[]', ?1, 'c', 'u')",
            [branch],
        )
        .unwrap();
        migrate(&mut conn).unwrap();
        set_branch(&conn, 1969, "next").unwrap();
        read_item(&conn, 1969).unwrap().earlier_branches
    };
    assert_eq!(earlier("dlp-data-conflicts"), ["dlp-evo-sources-note", "dlp-data-conflicts"]);
    assert_eq!(earlier("other"), ["other"]);
}

#[test]
fn a_project_fixed_to_a_claude_account_keeps_it_on_github_runners() {
    let mut c = migrated_until("project_github_runner_account:");
    for id in ["work", "main", "deepseek", "automatic", "never-set"] {
        c.execute("INSERT INTO projects (id, name, created_at, updated_at) VALUES (?1, ?1, '', '')", [id]).unwrap();
    }
    let settings = [
        ("claude_account_kinds", r#"{"ds":"deepseek"}"#),
        ("project_account:work", "w"),
        ("project_automatic:work", "0"),
        ("project_automatic:main", "0"),
        ("project_account:deepseek", "ds"),
        ("project_automatic:deepseek", "0"),
        ("project_account:automatic", "w"),
        ("project_automatic:automatic", "1"),
    ];
    settings.iter().for_each(|(key, value)| set_setting(&c, key, value).unwrap());
    migrate(&mut c).unwrap();
    let kept = |id: &str| get_setting(&c, &format!("project_github_runner_account:{id}")).unwrap();
    assert_eq!((kept("work").as_deref(), kept("main").as_deref()), (Some("w"), Some("@main")));
    assert_eq!((kept("deepseek"), kept("automatic"), kept("never-set")), (None, None, None));
}

#[test]
fn slack_tabs_with_nothing_unread_count_as_read_in_harness_and_channel_tabs_as_holding_thread_replies() {
    let mut conn = migrated_until("ADD COLUMN slack_read_ts");
    conn.execute_batch(
        "INSERT INTO slack_threads (id, channel, channel_name, thread_ts, reply_to, in_thread, direct, permalink, created_at, unread) VALUES
             (1, 'C1', 'a', '1.0', 'thread', 1, 0, '', 'x', 0),
             (2, 'C2', 'b', '1.0', 'channel', 0, 0, '', 'x', 2),
             (3, 'C3', 'c', '1.0', 'thread', 0, 0, '', 'x', 0);
         INSERT INTO slack_messages (thread_id, ts, user, name, text) VALUES (1, '1.0', 'U1', 'ann', 'a'), (1, '2.0', 'U1', 'ann', 'b'),
             (2, '3.0', 'U1', 'ann', 'c');",
    )
    .unwrap();
    migrate(&mut conn).unwrap();
    let harness_read = |id: i64| -> Option<String> { conn.query_row("SELECT harness_read_ts FROM slack_threads WHERE id = ?1", [id], |r| r.get(0)).unwrap() };
    assert_eq!((harness_read(1).as_deref(), harness_read(2), harness_read(3)), (Some("2.0"), None, None));
    let holds = |id: i64| slack_thread(&conn, id).unwrap().holds_thread_replies;
    assert_eq!((holds(1), holds(2), holds(3)), (false, true, false));
}
