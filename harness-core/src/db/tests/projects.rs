use super::*;

#[test]
fn a_new_project_has_no_links_and_follows_the_app_wide_switches() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let got = rename_project(&conn, &p.id, "q").unwrap();
    let want = Project { name: "q".into(), updated_at: got.updated_at.clone(), automatic: true, ..p };
    assert_eq!(got, want);
    assert_eq!((got.session_ids.len(), got.project_contexts.len(), got.files.len()), (0, 0, 0));
    assert_eq!((got.account, got.production, got.dependabot_prs, got.dependabot_overrides.len(), got.pr_visibility.len(), got.queue), (None, false, true, 0, 0, 0));
}

#[test]
fn a_project_reads_its_links_in_order_and_its_settings() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let other = create_project(&conn, "o").unwrap();
    for s in ["s2", "s1"] {
        set_project_session(&conn, &p.id, s, true).unwrap();
    }
    set_project_session(&conn, &other.id, "s9", true).unwrap();
    for c in ["/b", "/a"] {
        add_project_context(&conn, &p.id, c).unwrap();
    }
    conn.execute("UPDATE project_contexts SET tmux_session = 'old' WHERE path = '/a'", []).unwrap();
    for f in ["/z.md", "/y.md"] {
        add_file(&conn, &p.id, f).unwrap();
    }
    set_setting(&conn, &account_key(&p.id), "work").unwrap();
    set_setting(&conn, &production_key(&p.id), "1").unwrap();
    set_setting(&conn, &dependabot_prs_key(&p.id), "0").unwrap();
    set_setting(&conn, &dependabot_overrides_key(&p.id), "{\"/a\":true,\"/b\":false}").unwrap();
    set_setting(&conn, &pr_visibility_key(&p.id), "{\"/a\":\"none\",\"/b\":\"all\"}").unwrap();
    for t in ["one", "two", "three"] {
        add_queue_item(&conn, &p.id, t, &[], "s", false).unwrap();
    }
    let gone = add_queue_item(&conn, &p.id, "gone", &[], "s", false).unwrap().id;
    archive_queue_item(&conn, gone, true).unwrap();
    add_conversation(&conn, &p.id, "hi", &[], "").unwrap();
    add_queue_item(&conn, &other.id, "elsewhere", &[], "s", false).unwrap();
    let got = set_project_session(&conn, &p.id, "s3", false).unwrap();
    let folder = |path: &str, tmux: Option<&str>| Folder { path: path.into(), tmux_session: tmux.map(Into::into) };
    assert_eq!(got.session_ids, ["s2", "s1"]);
    assert_eq!(got.project_contexts, [folder("/b", None), folder("/a", Some("old"))]);
    assert_eq!(got.files, ["/z.md", "/y.md"]);
    assert_eq!((got.account.as_deref(), got.account_kind, got.production, got.dependabot_prs, got.queue), (Some("work"), crate::accounts::Kind::Claude, true, false, 3));
    assert_eq!(got.dependabot_overrides, HashMap::from([("/a".to_string(), true), ("/b".to_string(), false)]));
    assert_eq!(got.pr_visibility, HashMap::from([("/a".to_string(), PrVisibility::None), ("/b".to_string(), PrVisibility::All)]));
}

#[test]
fn a_project_on_a_deepseek_account_says_so() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    set_setting(&conn, "claude_account_kinds", r#"{"ds":"deepseek"}"#).unwrap();
    set_setting(&conn, &account_key(&p.id), "ds").unwrap();
    assert_eq!(archive_project(&conn, &p.id).unwrap().account_kind, crate::accounts::Kind::DeepSeek);
}

#[test]
fn a_project_reads_an_empty_account_or_unreadable_overrides_as_none() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    set_setting(&conn, &account_key(&p.id), "").unwrap();
    set_setting(&conn, &production_key(&p.id), "yes").unwrap();
    set_setting(&conn, &dependabot_prs_key(&p.id), "1").unwrap();
    set_setting(&conn, &dependabot_overrides_key(&p.id), "x").unwrap();
    set_setting(&conn, &pr_visibility_key(&p.id), "{\"/a\":\"some\"}").unwrap();
    let got = archive_project(&conn, &p.id).unwrap();
    assert_eq!((got.account, got.production, got.dependabot_prs, got.dependabot_overrides.len(), got.pr_visibility.len()), (None, false, true, 0, 0));
}

#[test]
fn a_projects_own_automatic_switch_overrides_the_app_wide_one() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let automatic = |app: Option<&str>, own: Option<&str>| {
        for (key, value) in [(AUTOMATIC.to_string(), app), (automatic_key(&p.id), own)] {
            match value {
                Some(v) => set_setting(&conn, &key, v).unwrap(),
                None => drop(conn.execute("DELETE FROM settings WHERE key = ?1", [key]).unwrap()),
            }
        }
        unarchive_project(&conn, &p.id).unwrap().automatic
    };
    assert!(automatic(None, None));
    assert!(automatic(Some("true"), None));
    assert!(!automatic(Some("false"), None));
    assert!(automatic(Some("false"), Some("1")));
    assert!(!automatic(None, Some("0")));
    assert!(!automatic(None, Some("true")));
}

#[test]
fn a_projects_queue_counts_only_the_items_below_in_progress() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    for state in ["queued", "clarify", "triaging", "stopped", "review", "working", "checks"] {
        let id = add_queue_item(&conn, &p.id, state, &[], "s", false).unwrap().id;
        conn.execute("UPDATE queue_items SET state = ?1 WHERE id = ?2", rusqlite::params![state, id]).unwrap();
    }
    assert_eq!(list_projects(&conn, false).unwrap()[0].queue, 4);
}

#[test]
fn live_queue_items_are_read_by_index_without_going_through_the_archived_ones() {
    let conn = open(":memory:").unwrap();
    let plan = |sql: &str| conn.query_row(&format!("EXPLAIN QUERY PLAN {sql}"), [], |r| r.get::<_, String>(3)).unwrap();
    let count = plan(&project_rows::COUNT_QUEUE.replace("?1", "'p'"));
    assert!(count.contains("live_queue_items_by_project"), "{count}");
    let in_order = plan("SELECT * FROM queue_items WHERE archived_at IS NULL ORDER BY position");
    assert!(in_order.contains("live_queue_items_by_position"), "{in_order}");
}

#[test]
fn changing_a_project_that_does_not_exist_says_so() {
    let conn = open(":memory:").unwrap();
    assert_eq!(rename_project(&conn, "gone", "new name"), Err("No project with id gone.".into()));
}

#[test]
fn copies_of_google_drive_documents_come_after_the_other_contexts() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "Alpha").unwrap();
    let copy = format!("/home/projects/{}/google-drive/Plan", p.id);
    for path in [copy.as_str(), "/code/alpha"] {
        add_project_context(&conn, &p.id, path).unwrap();
    }
    assert_eq!(list_projects(&conn, true).unwrap()[0].project_contexts.iter().map(|f| f.path.as_str()).collect::<Vec<_>>(), ["/code/alpha", copy.as_str()]);
}
