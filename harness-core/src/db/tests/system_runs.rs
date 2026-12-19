use super::*;

#[test]
fn a_run_is_listed_newest_first_with_its_end_and_error() {
    let conn = open(":memory:").unwrap();
    let first = start_system_run(&conn, "judge", "Judge #4", "s1").unwrap();
    let second = start_system_run(&conn, "triager", "Triage T9", "s2").unwrap();
    end_system_run(&conn, first, Some("timed out")).unwrap();
    let runs = list_system_runs(&conn).unwrap();
    assert_eq!(runs.iter().map(|r| r.id).collect::<Vec<_>>(), [second, first]);
    assert_eq!((runs[0].ended_at.is_none(), runs[0].session_id.as_str()), (true, "s2"));
    assert_eq!((runs[1].ended_at.is_some(), runs[1].error.as_deref()), (true, Some("timed out")));
}
