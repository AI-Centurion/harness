use super::*;

/// An empty folder for a test's database file, named for the test.
fn folder(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("harness-db-open-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn journal_mode(conn: &Connection) -> String {
    conn.query_row("PRAGMA journal_mode", [], |r| r.get(0))
        .unwrap()
}

#[test]
fn a_database_file_is_put_in_write_ahead_log_mode_for_every_connection() {
    let dir = folder("mode");
    let path = dir.join("harness.db");
    // As the database was before: made in SQLite's default mode, with a connection of another process still open.
    let before = Connection::open(&path).unwrap();
    assert_eq!(journal_mode(&before), "delete");
    let app = open(&path).unwrap();
    assert_eq!(journal_mode(&app), "wal");
    assert_eq!(journal_mode(&open_existing(&path).unwrap()), "wal");
    // The connection that was open learns the mode at its next read of the file.
    before
        .query_row("SELECT count(*) FROM settings", [], |_| Ok(()))
        .unwrap();
    assert_eq!(journal_mode(&before), "wal");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_write_does_not_wait_for_a_read_under_way_nor_a_read_for_a_write() {
    let dir = folder("readers");
    let path = dir.join("harness.db");
    let app = open(&path).unwrap();
    let command = open_existing(&path).unwrap();
    // Any wait would be a failure here, not a pause of `LOCK_WAIT`.
    for conn in [&app, &command] {
        conn.busy_timeout(std::time::Duration::ZERO).unwrap();
    }
    command
        .execute_batch("BEGIN; SELECT count(*) FROM settings;")
        .unwrap();
    set_setting(&app, "theme", "dark").unwrap();
    app.execute_batch("BEGIN IMMEDIATE; UPDATE settings SET value = 'light' WHERE key = 'theme';")
        .unwrap();
    let read: i64 = open_existing(&path)
        .unwrap()
        .query_row(
            "SELECT count(*) FROM settings WHERE key = 'theme'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(read, 1);
    app.execute_batch("COMMIT").unwrap();
    command.execute_batch("COMMIT").unwrap();
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn an_in_memory_database_opens_as_before() {
    assert_eq!(journal_mode(&open(":memory:").unwrap()), "memory");
}

#[test]
fn a_database_another_connection_is_writing_keeps_its_mode_and_still_opens_later() {
    let dir = folder("busy");
    let path = dir.join("harness.db");
    let writer = Connection::open(&path).unwrap();
    writer
        .execute_batch("CREATE TABLE t (x); BEGIN EXCLUSIVE")
        .unwrap();
    let waiting = Connection::open(&path).unwrap();
    waiting.busy_timeout(std::time::Duration::ZERO).unwrap();
    write_ahead(&waiting);
    writer.execute_batch("COMMIT").unwrap();
    assert_eq!(journal_mode(&waiting), "delete");
    assert_eq!(journal_mode(&open(&path).unwrap()), "wal");
    std::fs::remove_dir_all(dir).unwrap();
}
