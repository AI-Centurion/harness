use super::*;

fn merged(day: &str, prs: i64, lines: i64) -> db::MergedDay {
    db::MergedDay {
        day: day.into(),
        prs,
        lines,
    }
}

fn sync(repo: &str, synced_day: Option<&str>, error: Option<&str>) -> db::MergedSync {
    db::MergedSync {
        repo: repo.into(),
        synced_day: synced_day.map(Into::into),
        error: error.map(Into::into),
    }
}

#[test]
fn the_figures_are_put_together_by_day_with_the_days_between_as_zeros() {
    let r = Recorded {
        merged: vec![merged("2026-03-01", 2, 12), merged("2026-03-03", 1, 1)],
        tickets: vec![("2026-03-01".into(), 3)],
        prompts: vec![db::PromptSizeDay {
            day: "2026-03-04".into(),
            count: 2,
            avg_in: 1500.0,
            avg_out: 1000.0,
        }],
        syncs: vec![],
    };
    let c = db::open(":memory:").unwrap();
    let days = metrics(r, |a, b| db::days_between(&c, a, b)).unwrap().days;
    let day =
        |day: &str, prs, lines, tickets, prompts, avg_prompt_bytes, avg_trimmed_prompt_bytes| {
            GlobalDay {
                day: day.into(),
                prs,
                lines,
                tickets,
                prompts,
                avg_prompt_bytes,
                avg_trimmed_prompt_bytes,
            }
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
    let none = Recorded {
        merged: vec![],
        tickets: vec![],
        prompts: vec![],
        syncs: vec![],
    };
    assert_eq!(
        metrics(none, |_, _| panic!("asked for days")),
        Ok(GlobalMetrics::default())
    );
}

#[test]
fn failed_syncs_are_told_and_repositories_never_synced_are_importing() {
    let syncs = vec![
        sync("o/done", Some("2026-03-03"), None),
        sync("o/new", None, None),
        sync("o/fails", Some("2026-03-01"), Some("offline")),
        sync("o/never", None, Some("not signed in")),
    ];
    let r = Recorded {
        merged: vec![],
        tickets: vec![],
        prompts: vec![],
        syncs,
    };
    let m = metrics(r, |_, _| Ok(vec![])).unwrap();
    assert_eq!(
        (m.unread, m.importing),
        (
            vec![
                "o/fails: offline".to_string(),
                "o/never: not signed in".into()
            ],
            vec!["o/new".to_string()]
        )
    );
}

#[test]
fn the_folders_are_one_projects_or_every_projects() {
    let c = db::open(":memory:").unwrap();
    let (p, q) = (
        db::create_project(&c, "p").unwrap(),
        db::create_project(&c, "q").unwrap(),
    );
    c.execute(
        "INSERT INTO project_contexts (project_id, path) VALUES (?1, '/p'), (?2, '/q'), (?2, '/p')",
        [&p.id, &q.id],
    )
    .unwrap();
    assert_eq!(folders(&c, None).unwrap(), ["/p", "/q"]);
    assert_eq!(folders(&c, Some(&p.id)).unwrap(), ["/p"]);
}

#[test]
fn a_repository_two_folders_share_is_listed_once_and_a_folder_without_origin_not_at_all() {
    let root = std::env::temp_dir().join(format!("harness-repos-of-{}", std::process::id()));
    let folder = |name: &str, origin: Option<&str>| {
        let f = root.join(name);
        std::fs::create_dir_all(&f).unwrap();
        git::run("git", &f, &["init", "-q"]).unwrap();
        if let Some(url) = origin {
            git::run("git", &f, &["remote", "add", "origin", url]).unwrap();
        }
        f.to_string_lossy().into_owned()
    };
    let (a, b, plain) = (
        folder("a", Some("git@github.com:O/R.git")),
        folder("b", Some("https://github.com/o/r")),
        folder("plain", None),
    );
    let repos = repos_of(&[a.clone(), b, plain]);
    std::fs::remove_dir_all(&root).unwrap();
    assert_eq!(repos, BTreeMap::from([("o/r".to_string(), a)]));
}
