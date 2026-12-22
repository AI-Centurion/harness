use super::*;
use crate::command_runs::{CommandUsage, FinishedCommand, RootProcess, StartedCommand};
use crate::folder_sizes::FolderSize;

fn finished(started_ms: i64, waited_seconds: Option<f64>) -> FinishedCommand {
    FinishedCommand {
        started: StartedCommand {
            command: "cargo test".into(),
            folder: "/a".into(),
            session: Some("s1".into()),
            started_ms,
            root: RootProcess::Id(1),
            waited_seconds,
        },
        folder: "/a/app".into(),
        seconds: 61.5,
        passed: Some(true),
        usage: Some(CommandUsage {
            processor_seconds: 200.0,
            peak_memory_bytes: 3,
            written_bytes: 4,
        }),
    }
}

#[test]
fn a_command_run_is_saved_with_its_folder_time_and_cost() {
    let conn = open(":memory:").unwrap();
    add_command_run(
        &conn,
        &finished(1_766_000_000_123, Some(9.0)),
        Some("o/app"),
        Some("abc"),
    )
    .unwrap();
    let row: String = conn
        .query_row(
            "SELECT concat_ws('|', command, folder, repository, commit_hash, session_id, is_check_step, started_at, seconds,
                 waited_seconds, passed, processor_seconds, peak_memory_bytes, written_bytes) FROM command_runs",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(
        row,
        "cargo test|/a/app|o/app|abc|s1|1|2025-12-17T19:33:20.123Z|61.5|9.0|1|200.0|3|4"
    );
}

#[test]
fn the_nights_folder_sizes_are_saved_and_records_older_than_30_days_deleted() {
    let conn = open(":memory:").unwrap();
    add_command_run(&conn, &finished(0, None), None, None).unwrap();
    add_command_run(&conn, &finished(crate::usage::now_ms(), None), None, None).unwrap();
    add_folder_sizes(
        &conn,
        &[FolderSize {
            folder: "/t/node_modules".into(),
            repository: None,
            bytes: 7,
        }],
    )
    .unwrap();
    let count = |table: &str| {
        conn.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| {
            r.get::<_, i64>(0)
        })
        .unwrap()
    };
    assert_eq!((count("command_runs"), count("folder_sizes")), (1, 1));
}

#[test]
fn the_records_read_are_the_last_days_runs_with_a_repository_and_the_last_nights_folders() {
    let conn = open(":memory:").unwrap();
    let now = crate::usage::now_ms();
    for (started_ms, repository) in [
        (now, Some("o/app")),
        (now, None),
        (now - 3 * 86_400_000, Some("o/app")),
    ] {
        add_command_run(&conn, &finished(started_ms, None), repository, None).unwrap();
    }
    let folder = FolderSize {
        folder: "/t/node_modules".into(),
        repository: Some("o/app".into()),
        bytes: 7,
    };
    add_folder_sizes(&conn, &[folder.clone()]).unwrap();
    conn.execute(
        "UPDATE folder_sizes SET measured_at = '2020-01-01T03:00:00.000Z'",
        [],
    )
    .unwrap();
    add_folder_sizes(&conn, &[folder.clone()]).unwrap();
    let records = command_records(&conn, 1).unwrap();
    let run = RecordedRun {
        repository: "o/app".into(),
        command: "cargo test".into(),
        seconds: 61.5,
        processor_seconds: Some(200.0),
        written_bytes: Some(4),
    };
    assert_eq!((records.runs, records.folders), (vec![run], vec![folder]));
    assert_eq!(command_records(&conn, 7).unwrap().runs.len(), 2);
}
