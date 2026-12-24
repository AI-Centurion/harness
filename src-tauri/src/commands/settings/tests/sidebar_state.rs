//! Checking collapsed groups and seen marks, and storing expanded Work rows.

use super::*;

#[test]
fn collapsed_groups_have_no_count_limit() {
    // The panel stores `<project id>/` plus `<project id>/<group>` for each of its 8 groups, and "/".
    let groups = ["", "Workers", "Pull requests", "Agents", "Project context", "Important files", "Artifacts", "Branches", "Working trees"];
    let mut all = vec!["/".to_string()];
    for p in 0..200 {
        let id = format!("{p:08}-0000-0000-0000-000000000000");
        all.extend(groups.iter().map(|g| format!("{id}/{g}")));
    }
    assert_eq!(check_collapsed_groups(&all), Ok(()));
    assert!(all.len() > 1000);
    assert!(check_collapsed_groups(&["".to_string()]).is_err());
    assert!(check_collapsed_groups(&["x".repeat(101)]).is_err());
}

#[test]
fn seen_rejects_empty_keys_and_unknown_ranks() {
    let one = |k: &str, r: i8| std::collections::BTreeMap::from([(k.to_string(), r)]);
    assert_eq!(check_seen(&one("q\n1", 3)), Ok(()));
    assert_eq!(check_seen(&one("q\n1", -1)), Ok(()));
    assert!(check_seen(&one("", 1)).is_err());
    assert!(check_seen(&one("q\n1", 4)).is_err());
    assert!(check_seen(&one("q\n1", -2)).is_err());
}

#[test]
fn expanded_work_rows_are_added_and_removed_one_at_a_time() {
    let c = memory_db();
    let set = |row: &str, expanded| set_work_row_expanded(&c, row.to_string(), expanded);
    assert_eq!(expanded_work_rows(&c), Ok(vec![]));
    set("p1//repo#4", true).unwrap();
    set("p1/agent-7", true).unwrap();
    set("p1//repo#4", true).unwrap();
    assert_eq!(expanded_work_rows(&c), Ok(vec!["p1/agent-7".to_string(), "p1//repo#4".to_string()]));
    set("p1/agent-7", false).unwrap();
    set("p1/never-shown", false).unwrap();
    assert_eq!(expanded_work_rows(&c), Ok(vec!["p1//repo#4".to_string()]));
    assert!(set("", true).is_err());
    assert!(set(&"x".repeat(2001), true).is_err());
}
