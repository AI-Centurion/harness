use super::*;

fn change(url: &str, day: &str, lines: i64) -> git::MergedChange {
    git::MergedChange { url: url.into(), day: day.into(), lines }
}

#[test]
fn a_pull_request_two_folders_share_counts_once_and_only_real_failures_are_told() {
    let folders = ["/a", "/b", "/plain", "/c"].map(String::from);
    let (merged, unread) = merged_in(&folders, |f| match f.to_str().unwrap() {
        "/a" => Ok(vec![change("u/1", "2026-03-01", 5), change("u/2", "2026-03-01", 1)]),
        "/b" => Ok(vec![change("u/1", "2026-03-01", 5)]),
        "/plain" => Err("Not a git repository.".into()),
        _ => Err("`gh` is not signed in to GitHub.".into()),
    });
    assert_eq!(merged, [change("u/1", "2026-03-01", 5), change("u/2", "2026-03-01", 1)]);
    assert_eq!(unread, ["/c: `gh` is not signed in to GitHub."]);
}

#[test]
fn the_figures_are_put_together_by_day_with_the_days_between_as_zeros() {
    let r = Recorded {
        folders: vec![],
        tickets: vec![("2026-03-01".into(), 3)],
        prompts: vec![db::PromptSizeDay { day: "2026-03-04".into(), count: 2, avg_in: 1500.0, avg_out: 1000.0 }],
    };
    let merged = [change("u/1", "2026-03-01", 5), change("u/2", "2026-03-01", 7), change("u/3", "2026-03-03", 1)];
    let c = db::open(":memory:").unwrap();
    let days = by_day(&r, &merged, |a, b| db::days_between(&c, a, b)).unwrap();
    let day = |day: &str, prs, lines, tickets, prompts, avg_prompt_bytes, avg_trimmed_prompt_bytes| GlobalDay {
        day: day.into(),
        prs,
        lines,
        tickets,
        prompts,
        avg_prompt_bytes,
        avg_trimmed_prompt_bytes,
    };
    assert_eq!(
        days,
        [
            day("2026-03-01", 2, 12, 3, 0, 0.0, 0.0),
            day("2026-03-02", 0, 0, 0, 0, 0.0, 0.0),
            day("2026-03-03", 1, 1, 0, 0, 0.0, 0.0),
            day("2026-03-04", 0, 0, 0, 2, 1500.0, 1000.0)
        ]
    );
    let none = Recorded { folders: vec![], tickets: vec![], prompts: vec![] };
    assert_eq!(by_day(&none, &[], |_, _| panic!("asked for days")), Ok(vec![]));
}

#[test]
fn the_recorded_figures_are_one_projects_or_every_projects() {
    let c = db::open(":memory:").unwrap();
    let (p, q) = (db::create_project(&c, "p").unwrap(), db::create_project(&c, "q").unwrap());
    c.execute("INSERT INTO project_contexts (project_id, path) VALUES (?1, '/p'), (?2, '/q'), (?2, '/p')", [&p.id, &q.id]).unwrap();
    db::record_prompt_size(&c, 10, 10).unwrap();
    assert_eq!(recorded(&c, None).unwrap().folders, ["/p", "/q"]);
    let one = recorded(&c, Some(&p.id)).unwrap();
    assert_eq!((one.folders, one.prompts.len()), (vec!["/p".to_string()], 1));
}
