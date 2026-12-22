use super::*;

#[test]
fn a_log_is_appended_to_until_it_is_full_and_then_set_aside() {
    let dir = std::env::temp_dir().join(format!("harness-log-file-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let path = dir.join("logs/harness.log");
    let aside = dir.join("logs/harness.log.1");
    writeln!(open(&path, 10).unwrap(), "one").unwrap();
    writeln!(open(&path, 10).unwrap(), "two").unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "one\ntwo\n");
    assert!(!aside.exists());
    writeln!(open(&path, 8).unwrap(), "three").unwrap();
    assert_eq!(std::fs::read_to_string(&aside).unwrap(), "one\ntwo\n");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "three\n");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn the_time_is_written_as_a_date_a_time_and_an_offset() {
    let now = now();
    let parts: Vec<&str> = now.split(' ').collect();
    assert_eq!(
        parts.iter().map(|p| p.len()).collect::<Vec<_>>(),
        [10, 8, 5],
        "{now}"
    );
}
