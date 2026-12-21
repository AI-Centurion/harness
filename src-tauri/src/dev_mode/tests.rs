use super::*;

#[test]
fn the_first_start_makes_a_production_project_for_the_clone_with_the_issue_proposed() {
    let conn = db::open(":memory:").unwrap();
    ensure_project(&conn, "/clone", "Harness #12", || Ok(Some("Add a thing".into()))).unwrap();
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
    ensure_project(&conn, "/clone", "Harness #12", || Ok(Some("Add a thing".into()))).unwrap();
    ensure_project(&conn, "/clone", "Harness #12", || panic!("the issue is not fetched again")).unwrap();
    assert_eq!(db::list_projects(&conn, false).unwrap().len(), 1);
}

#[test]
fn no_project_is_made_when_the_issue_cannot_be_read() {
    let conn = db::open(":memory:").unwrap();
    assert!(ensure_project(&conn, "/clone", "Harness #12", || Err("offline".into())).is_err());
    assert!(db::list_projects(&conn, false).unwrap().is_empty());
}

#[test]
fn a_start_without_an_issue_makes_the_project_with_an_empty_queue() {
    let conn = db::open(":memory:").unwrap();
    ensure_project(&conn, "/clone", "Harness", || Ok(None)).unwrap();
    let project = db::list_projects(&conn, false).unwrap().into_iter().next().unwrap();
    assert_eq!(project.name, "Harness");
    assert!(project.production);
    assert!(db::queue_items(&conn, &project.id).unwrap().is_empty());
}

#[test]
fn the_build_link_is_written_beside_its_secret() {
    let conn = db::open(":memory:").unwrap();
    let dir = std::env::temp_dir().join(format!("harness-dev-link-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("link");
    std::fs::write(&file, "the-secret\n").unwrap();
    seed_link(&conn, &file).unwrap();
    let written = std::fs::read_to_string(dir.join("url")).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(written, crate::remote::build_link("the-secret").unwrap());
}

#[test]
fn the_proposal_names_the_branch_to_build_on_and_the_issue() {
    let text = proposal(12, "Add a thing", "Details", "feature/12-add-a-thing");
    assert!(text.starts_with("Add a thing\n\nDetails\n\n"), "{text}");
    assert!(text.contains("into `feature/12-add-a-thing`"), "{text}");
    assert!(text.contains("issue #12 of AI-Centurion/harness"), "{text}");
}
