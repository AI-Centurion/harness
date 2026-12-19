use super::*;
use crate::git::MergedChange;

fn change(url: &str, merged_at: &str, lines: i64) -> MergedChange {
    MergedChange {
        url: url.into(),
        merged_at: merged_at.into(),
        lines,
    }
}

fn day_of(conn: &Connection, sql: &str) -> String {
    conn.query_row(&format!("SELECT {sql}"), [], |r| r.get(0))
        .unwrap()
}

#[test]
fn a_repository_never_synced_reads_a_year_and_then_from_the_day_before_the_last_read() {
    let conn = open(":memory:").unwrap();
    let days = merged_sync_days(&conn, "O/R").unwrap();
    assert_eq!(
        (days.len(), days[0].clone(), days.last().cloned()),
        (
            366,
            day_of(&conn, "date('now', '-365 days')"),
            Some(day_of(&conn, "date('now')"))
        )
    );
    let three_back = day_of(&conn, "date('now', '-3 days')");
    record_merged_prs(&conn, "o/r", &[], &three_back).unwrap();
    assert_eq!(
        merged_sync_days(&conn, "O/R").unwrap()[0],
        day_of(&conn, "date('now', '-4 days')")
    );
    record_merged_sync_error(&conn, "o/r", "offline").unwrap();
    assert_eq!(
        merged_sync_days(&conn, "o/r").unwrap().len(),
        5,
        "a failure keeps the day read up to"
    );
}

#[test]
fn merged_pull_requests_are_counted_by_day_once_each_in_the_repositories_asked_for() {
    let conn = open(":memory:").unwrap();
    let a = [
        change("u/1", "2026-03-01T10:00:00Z", 5),
        change("u/2", "2026-03-01T23:00:00Z", 7),
        change("u/3", "2026-03-03T01:00:00Z", 1),
    ];
    record_merged_prs(&conn, "O/A", &a, "2026-03-03").unwrap();
    record_merged_prs(&conn, "o/a", &a[..1], "2026-03-03").unwrap();
    record_merged_prs(
        &conn,
        "o/b",
        &[change("u/9", "2026-03-01T00:00:00Z", 100)],
        "2026-03-03",
    )
    .unwrap();
    let day = |day: &str, prs, lines| MergedDay {
        day: day.into(),
        prs,
        lines,
    };
    assert_eq!(
        merged_per_day(&conn, &["o/A".into()]),
        Ok(vec![day("2026-03-01", 2, 12), day("2026-03-03", 1, 1)])
    );
    assert_eq!(
        merged_per_day(&conn, &["o/a".into(), "o/b".into()]).unwrap()[0],
        day("2026-03-01", 3, 112)
    );
    assert_eq!(merged_per_day(&conn, &[]), Ok(vec![]));
}

#[test]
fn the_sync_state_tells_never_synced_from_failed() {
    let conn = open(":memory:").unwrap();
    record_merged_sync_error(&conn, "o/fails", "offline").unwrap();
    record_merged_prs(&conn, "o/done", &[], "2026-03-03").unwrap();
    let repos = ["o/new", "o/fails", "O/Done"].map(String::from);
    let sync = |repo: &str, synced_day: Option<&str>, error: Option<&str>| MergedSync {
        repo: repo.into(),
        synced_day: synced_day.map(Into::into),
        error: error.map(Into::into),
    };
    assert_eq!(
        merged_syncs(&conn, &repos),
        Ok(vec![
            sync("o/new", None, None),
            sync("o/fails", None, Some("offline")),
            sync("O/Done", Some("2026-03-03"), None)
        ])
    );
}
