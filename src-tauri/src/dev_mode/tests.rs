use super::*;

#[test]
fn the_first_start_makes_a_production_project_for_the_clone_with_the_issue_proposed() {
    let conn = db::open(":memory:").unwrap();
    ensure_project(&conn, "/clone", 12, || Ok("Add a thing".into())).unwrap();
    let ids = db::projects_with_context(&conn, "/clone").unwrap();
    assert_eq!(ids.len(), 1);
    let project = db::list_projects(&conn, false).unwrap().into_iter().find(|p| p.id == ids[0]).unwrap();
    assert_eq!(project.name, "Harness #12");
    assert!(project.production);
    let items = db::queue_items(&conn, &project.id).unwrap();
    assert_eq!(items.iter().map(|i| (i.state.as_str(), i.text.as_str())).collect::<Vec<_>>(), [("proposed", "Add a thing")]);
}

#[test]
fn a_later_start_leaves_the_project_and_its_queue_as_they_are() {
    let conn = db::open(":memory:").unwrap();
    ensure_project(&conn, "/clone", 12, || Ok("Add a thing".into())).unwrap();
    ensure_project(&conn, "/clone", 12, || panic!("the issue is not fetched again")).unwrap();
    assert_eq!(db::list_projects(&conn, false).unwrap().len(), 1);
}

#[test]
fn no_project_is_made_when_the_issue_cannot_be_read() {
    let conn = db::open(":memory:").unwrap();
    assert!(ensure_project(&conn, "/clone", 12, || Err("offline".into())).is_err());
    assert!(db::list_projects(&conn, false).unwrap().is_empty());
}

#[test]
fn the_proposal_names_the_branch_to_build_on_and_the_issue() {
    let text = proposal(12, "Add a thing", "Details", "feature/12-add-a-thing");
    assert!(text.starts_with("Add a thing\n\nDetails\n\n"), "{text}");
    assert!(text.contains("into `feature/12-add-a-thing`"), "{text}");
    assert!(text.contains("issue #12 of codeallthethingz/harness-harness"), "{text}");
}
