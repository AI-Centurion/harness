use super::*;

#[test]
fn times_add_up_spans_between_events() {
    let e = |kind: &str, at: f64| Event {
        kind: kind.into(),
        detail: None,
        at,
        started: None,
        finished: None,
    };
    let run = |at: f64, started: f64, finished: f64, passed: bool| Event {
        kind: "checks_run".into(),
        detail: Some(format!(r#"{{"head":"h","passed":{passed}}}"#)),
        at,
        started: Some(started),
        finished: Some(finished),
    };
    let action = |what: &str, at: f64| Event {
        kind: "action".into(),
        detail: Some(what.into()),
        ..e("", at)
    };
    let events = [
        e("created", 0.0),
        e("triaging", 0.0),
        e("queued", 10.0),
        e("working", 30.0),
        e("asked", 40.0),
        action("answer", 45.0),
        e("answered", 45.0),
        e("queued", 50.0), // the worker died; a second attempt
        e("working", 60.0),
        e("checks", 100.0),
        e("conflict", 110.0),
        run(120.0, 100.0, 115.0, false),
        e("conflict_cleared", 125.0),
        run(160.0, 130.0, 150.0, true),
        e("archived", 160.0),
        action("merge", 170.0),
    ];
    let t = times(&events, 1000.0);
    assert_eq!(
        (t.total, t.queued, t.working, t.waiting, t.conflict),
        (160.0, 30.0, 60.0, 5.0, 15.0)
    );
    assert_eq!(
        (
            t.questions,
            t.checks,
            t.checks_runs,
            t.checks_failed,
            t.fixing
        ),
        (vec![5.0], 35.0, 2, 1, 15.0)
    );
    assert_eq!(
        t.touches.into_iter().collect::<Vec<_>>(),
        [("answer".to_string(), 1), ("merge".to_string(), 1)]
    );
    // Still live: spans run to now, and an open question counts as waiting.
    let t = times(
        &[e("created", 0.0), e("working", 0.0), e("asked", 5.0)],
        20.0,
    );
    assert_eq!((t.total, t.working, t.waiting), (20.0, 20.0, 15.0));
}

#[test]
fn state_changes_and_archiving_are_recorded_as_events() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let id = add_queue_item(&conn, &p.id, "a", &[], "s", false)
        .unwrap()
        .id;
    fail_all_triage(&conn).unwrap();
    archive_queue_item(&conn, id, true).unwrap();
    let kinds: Vec<String> = conn
        .prepare("SELECT kind FROM queue_events WHERE item_id = ?1 ORDER BY rowid")
        .unwrap()
        .query_map([id], |r| r.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    assert_eq!(kinds, ["created", "triaging", "failed", "archived"]);
    assert_eq!(
        archived_queue_items(&conn, &p.id, true, &ArchivePage::ALL).unwrap()[0]
            .times
            .touches
            .len(),
        0
    );
}

#[test]
fn usage_saved_twice_for_a_session_keeps_one_row_and_counts_tools_by_filter() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let id = add_queue_item(&conn, &p.id, "a", &[], "s", false)
        .unwrap()
        .id;
    let mut u = crate::sessions::Usage {
        model: Some("m".into()),
        tokens: [1, 2, 3, 4],
        agent_secs: 5.0,
        tools: [(("Bash".into(), "git".into()), 2)].into(),
    };
    save_usage(&conn, id, "worker", "s1", &u).unwrap();
    u.tools.insert(("Read".into(), String::new()), 1);
    save_usage(&conn, id, "worker", "s1", &u).unwrap();
    save_usage(&conn, id, "worker", "s2", &u).unwrap();
    archive_queue_item(&conn, id, false).unwrap();
    let a = &archived_queue_items(&conn, &p.id, false, &ArchivePage::ALL).unwrap()[0].usage;
    assert_eq!(
        (
            a.input,
            a.cache_write,
            a.agent_secs,
            a.sessions,
            a.models.clone()
        ),
        (2, 8, 10.0, 2, vec!["m".to_string()])
    );
    let git = ToolCount {
        tool: "Bash".into(),
        program: "git".into(),
        calls: 4,
        items: 1,
    };
    assert_eq!(
        tool_counts(&conn, &p.id, Some("prototype"), Some("m"), None, None).unwrap()[0],
        git
    );
    assert_eq!(
        tool_counts(&conn, &p.id, None, Some("other"), None, None).unwrap(),
        []
    );
    assert_eq!(
        tool_counts(&conn, &p.id, None, None, None, Some("2000-01-01")).unwrap(),
        []
    );
}

#[test]
fn metrics_add_up_two_archived_items_and_narrow_by_filter() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let a = add_queue_item(&conn, &p.id, "a", &[], "s", false)
        .unwrap()
        .id;
    let b = add_queue_item(&conn, &p.id, "b", &[], "s", false)
        .unwrap()
        .id;
    let gone = add_queue_item(&conn, &p.id, "c", &[], "s", false)
        .unwrap()
        .id;
    set_spawn(&conn, b, a, "proposed").unwrap();
    let usage = |model: &str, agent_secs: f64| crate::sessions::Usage {
        model: Some(model.into()),
        tokens: [1, 2, 3, 4],
        agent_secs,
        tools: [(("Bash".into(), "git".into()), 2)].into(),
    };
    save_usage(&conn, a, "worker", "s1", &usage("m1", 10.0)).unwrap();
    save_usage(&conn, b, "worker", "s2", &usage("m2", 30.0)).unwrap();
    add_event(&conn, a, "action", Some("answer")).unwrap();
    for (id, deleted) in [(a, false), (b, false), (gone, true)] {
        archive_queue_item(&conn, id, deleted).unwrap();
    }
    let all = project_metrics(&conn, &p.id, &MetricFilters::default()).unwrap();
    assert_eq!(
        (all.items, all.finished, all.discarded, all.conversations),
        (2, 2, 1, 0)
    );
    assert_eq!(all.times["agent"] / all.items as f64, 20.0);
    assert_eq!(
        all.tools,
        [ToolCount {
            tool: "Bash".into(),
            program: "git".into(),
            calls: 4,
            items: 2
        }]
    );
    assert_eq!(
        all.tokens
            .iter()
            .map(|t| (t.model.as_str(), t.output))
            .collect::<Vec<_>>(),
        [("m1", 2), ("m2", 2)]
    );
    assert_eq!(
        (
            all.touches[0].count,
            all.spawned["before_pr"],
            all.models.len()
        ),
        (1, 1, 2)
    );
    let m2 = MetricFilters {
        model: Some("m2".into()),
        ..Default::default()
    };
    let one = project_metrics(&conn, &p.id, &m2).unwrap();
    assert_eq!(
        (
            one.items,
            one.discarded,
            one.times["agent"],
            one.tools[0].calls
        ),
        (1, 0, 30.0, 2)
    );
    let ids = |figure: &str| {
        metric_items(&conn, &p.id, &MetricFilters::default(), figure)
            .unwrap()
            .iter()
            .map(|a| a.item.id)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        (
            ids("discarded"),
            ids("touch:answer"),
            ids("spawned:before_pr")
        ),
        (vec![gone], vec![a], vec![b])
    );
    assert_eq!(ids("tool:Bash:git").len(), 2);
    assert_eq!(ids("time:agent").len(), 2);
}

#[test]
fn daily_figures_count_finished_items_by_archive_day_with_gaps_as_zeros() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let ids: Vec<i64> = (0..3)
        .map(|i| {
            add_queue_item(&conn, &p.id, &i.to_string(), &[], "s", false)
                .unwrap()
                .id
        })
        .collect();
    for &id in &ids {
        archive_queue_item(&conn, id, false).unwrap();
    }
    for (id, day) in ids.iter().zip([
        "2026-01-01T10:00:00.000Z",
        "2026-01-01T23:00:00.000Z",
        "2026-01-03T01:00:00.000Z",
    ]) {
        conn.execute(
            "UPDATE queue_items SET archived_at = ?2 WHERE id = ?1",
            params![id, day],
        )
        .unwrap();
    }
    conn.execute(
        "INSERT INTO queue_events VALUES (?1, '2026-01-01T10:00:00.000Z', 'checks_run', '{\"head\":\"h\",\"passed\":true,\"started\":\"2026-01-01T09:00:00Z\",\"finished\":\"2026-01-01T09:01:00Z\"}')",
        [ids[0]],
    )
    .unwrap();
    let daily = project_metrics(&conn, &p.id, &MetricFilters::default())
        .unwrap()
        .daily;
    let days: Vec<(String, i64)> = daily.iter().map(|d| (d.day.clone(), d.finished)).collect();
    assert_eq!(
        days,
        [
            ("2026-01-01".into(), 2),
            ("2026-01-02".into(), 0),
            ("2026-01-03".into(), 1)
        ]
    );
    // 60 s of checks across the two items finished on the first day.
    assert_eq!(
        daily.iter().map(|d| d.checks).collect::<Vec<_>>(),
        [30.0, 0.0, 0.0]
    );
    assert_eq!(
        metric_items(&conn, &p.id, &MetricFilters::default(), "day:2026-01-01")
            .unwrap()
            .len(),
        2
    );
    let to = MetricFilters {
        to: Some("2026-01-02".into()),
        ..Default::default()
    };
    assert_eq!(project_metrics(&conn, &p.id, &to).unwrap().daily.len(), 1);
}

#[test]
fn finished_per_hour_today_counts_finished_items_by_local_hour_across_projects() {
    let conn = open(":memory:").unwrap();
    let (p, q) = (
        create_project(&conn, "p").unwrap(),
        create_project(&conn, "q").unwrap(),
    );
    let new = |project: &str| {
        add_queue_item(&conn, project, "t", &[], "s", false)
            .unwrap()
            .id
    };
    let (early, late, other, gone, yesterday) =
        (new(&p.id), new(&p.id), new(&q.id), new(&p.id), new(&p.id));
    let talk = add_conversation(&conn, &p.id, "hi", &[], "").unwrap().id;
    // Never archived: still in the queue.
    new(&p.id);
    for (id, deleted) in [
        (early, false),
        (late, false),
        (other, false),
        (gone, true),
        (yesterday, false),
        (talk, false),
    ] {
        archive_queue_item(&conn, id, deleted).unwrap();
    }
    // `archived_at` is in UTC: each item is moved to a local time of today, given as minutes after local midnight.
    let at = |ids: &[i64], minutes: i64| {
        for &id in ids {
            conn.execute(
                "UPDATE queue_items SET archived_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now', 'localtime', 'start of day', ?2, 'utc') WHERE id = ?1",
                params![id, format!("{minutes:+} minutes")],
            )
            .unwrap();
        }
    };
    at(&[early, gone, talk], 30);
    at(&[late, other], 13 * 60 + 5);
    at(&[yesterday], -30);
    let mut want = [0; 24];
    want[0] = 1;
    want[13] = 2;
    assert_eq!(finished_per_hour_today(&conn), Ok(want));
}

#[test]
fn a_groups_first_archived_item_carries_the_groups_lines() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let root = add_queue_item(&conn, &p.id, "a", &[], "s", false)
        .unwrap()
        .id;
    let child = add_queue_item(&conn, &p.id, "b", &[], "s", false)
        .unwrap()
        .id;
    let lone = add_queue_item(&conn, &p.id, "c", &[], "s", false)
        .unwrap()
        .id;
    set_spawn(&conn, child, root, "proposed").unwrap();
    let u = crate::sessions::Usage {
        model: Some("m".into()),
        tokens: [1, 2, 3, 4],
        agent_secs: 5.0,
        tools: Default::default(),
    };
    save_usage(&conn, root, "worker", "s1", &u).unwrap();
    save_usage(&conn, child, "worker", "s2", &u).unwrap();
    for id in [root, child, lone] {
        archive_queue_item(&conn, id, false).unwrap();
    }
    let list = archived_queue_items(&conn, &p.id, false, &ArchivePage::ALL).unwrap();
    let get = |id| list.iter().find(|a| a.item.id == id).unwrap();
    assert_eq!(
        get(root).usage_line,
        "m · agent 5 s over 1 session · tokens in 1, out 2, cache read 3, cache write 4"
    );
    assert_eq!(
        get(root).group_usage_line.as_deref(),
        Some("m · agent 10 s over 2 sessions · tokens in 2, out 4, cache read 6, cache write 8")
    );
    assert!(get(root)
        .group_times_line
        .as_deref()
        .is_some_and(|l| l.starts_with("total ")));
    assert_eq!(
        (
            get(child).group_times_line.clone(),
            get(lone).group_usage_line.clone()
        ),
        (None, None)
    );
    assert_eq!(get(lone).usage_line, "");
}

#[test]
fn spawned_items_join_their_parents_group() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let root = add_queue_item(&conn, &p.id, "a", &[], "s", false)
        .unwrap()
        .id;
    let early = add_queue_item(&conn, &p.id, "b", &[], "s", false)
        .unwrap()
        .id;
    set_spawn(&conn, early, root, "proposed").unwrap();
    conn.execute(
        "UPDATE queue_items SET pr_number = 7, pr_folder = '/f' WHERE id = ?1",
        [root],
    )
    .unwrap();
    let n = |number| NewFinishing {
        project: &p.id,
        position: 0,
        kind: "checks",
        text: "t",
        description: "t",
        model: "m",
        branch: None,
        worktree: None,
        number,
        folder: "/f",
        triager: None,
        merged: None,
    };
    let late = add_finishing_item(&conn, &n(7)).unwrap();
    let orphan = add_finishing_item(&conn, &n(8)).unwrap();
    let get = |id| {
        conn.query_row(
            "SELECT group_id, parent_id, spawn_type, spawn_kind FROM queue_items WHERE id = ?1",
            [id],
            |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, Option<i64>>(1)?,
                    r.get::<_, Option<String>>(2)?,
                    r.get::<_, Option<String>>(3)?,
                ))
            },
        )
        .unwrap()
    };
    assert_eq!(get(root), (root, None, None, None));
    assert_eq!(
        get(early),
        (
            root,
            Some(root),
            Some("before_pr".into()),
            Some("proposed".into())
        )
    );
    assert_eq!(
        get(late),
        (
            root,
            Some(root),
            Some("follow_up".into()),
            Some("checks".into())
        )
    );
    assert_eq!(get(orphan), (orphan, None, None, None));
    assert_eq!(
        spawn_counts(&conn, &p.id).unwrap(),
        [(root, "before_pr".into(), 1), (root, "follow_up".into(), 1)]
    );
}

#[test]
fn metric_items_lists_the_items_behind_each_figure() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let new = |t: &str| add_queue_item(&conn, &p.id, t, &[], "s", false).unwrap().id;
    let (a, b, gone) = (new("a"), new("b"), new("c"));
    let talk = add_conversation(&conn, &p.id, "hi", &[], "").unwrap().id;
    set_spawn(&conn, b, a, "proposed").unwrap();
    let usage = |model: Option<&str>| crate::sessions::Usage {
        model: model.map(Into::into),
        tokens: [1, 2, 3, 4],
        agent_secs: 5.0,
        tools: [(("Bash".into(), "git".into()), 1)].into(),
    };
    save_usage(&conn, a, "worker", "s1", &usage(Some("m1"))).unwrap();
    save_usage(&conn, talk, "worker", "s2", &usage(None)).unwrap();
    add_event(&conn, b, "action", None).unwrap();
    add_event(&conn, a, "action", Some("merge")).unwrap();
    for (id, deleted) in [(a, false), (b, false), (gone, true), (talk, false)] {
        archive_queue_item(&conn, id, deleted).unwrap();
    }
    conn.execute(
        "UPDATE queue_items SET archived_at = '2026-01-02T00:00:00.000Z' WHERE id = ?1",
        [b],
    )
    .unwrap();
    conn.execute(
        "UPDATE queue_items SET archived_at = '2026-01-01T00:00:00.000Z' WHERE id IN (?1, ?2, ?3)",
        [a, gone, talk],
    )
    .unwrap();
    let all = MetricFilters::default();
    let ids = |f: &MetricFilters, figure: &str| {
        metric_items(&conn, &p.id, f, figure)
            .map(|l| l.iter().map(|a| a.item.id).collect::<Vec<_>>())
    };
    let cases: [(&str, Vec<i64>); 14] = [
        ("finished", vec![b, a]),
        ("discarded", vec![gone]),
        ("conversations", vec![talk]),
        ("touch:merge", vec![a]),
        ("touch:", vec![b]),
        ("model:m1", vec![a]),
        ("model:", vec![talk]),
        ("tool:Bash:git", vec![talk, a]),
        ("tool:Bash", vec![]),
        ("spawned:before_pr", vec![b]),
        ("time:agent", vec![talk, a]),
        ("time:checks", vec![]),
        ("day:2026-01-01", vec![a]),
        ("day:2026-01-02", vec![b]),
    ];
    for (figure, want) in cases {
        assert_eq!(ids(&all, figure), Ok(want), "{figure}");
    }
    let m1 = MetricFilters {
        model: Some("m1".into()),
        ..Default::default()
    };
    assert_eq!(ids(&m1, "tool:Bash:git"), Ok(vec![a]));
    assert_eq!(ids(&m1, "finished"), Ok(vec![a]));
    assert_eq!(ids(&all, "nope:x"), Err("No such figure: nope:x".into()));
    // Without a colon the figure's argument is empty.
    assert_eq!(ids(&all, "touch"), Ok(vec![b]));
    assert_eq!(ids(&all, "time"), Ok(vec![]));
}
