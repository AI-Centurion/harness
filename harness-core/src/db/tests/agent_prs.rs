use super::*;

#[test]
fn lists_the_project_of_each_item_that_opened_a_pull_request_in_the_folder() {
    let conn = open(":memory:").unwrap();
    let (a, b) = (
        create_project(&conn, "a").unwrap(),
        create_project(&conn, "b").unwrap(),
    );
    add_project_context(&conn, &a.id, "/r").unwrap();
    add_project_context(&conn, &b.id, "/r").unwrap();
    let item = |p: &str, folder: Option<&str>, number: Option<i64>, branch: Option<&str>| {
        let id = add_queue_item(&conn, p, "t", &[], "s", false).unwrap().id;
        conn.execute(
            "UPDATE queue_items SET pr_folder = ?2, pr_number = ?3, branch = ?4 WHERE id = ?1",
            params![id, folder, number, branch],
        )
        .unwrap();
    };
    item(&b.id, Some("/r"), Some(103), Some("strict-mcp"));
    item(&a.id, None, None, Some("working"));
    item(&a.id, Some("/other"), Some(5), Some("elsewhere"));
    item(&b.id, None, None, None);
    let found = agent_prs(&conn, "/r").unwrap();
    let pr = |number: Option<i64>, branch: &str, project: &str| AgentPr {
        number,
        branch: Some(branch.into()),
        project: project.into(),
    };
    assert_eq!(
        found,
        [
            pr(Some(103), "strict-mcp", &b.id),
            pr(None, "working", &a.id)
        ]
    );
    assert_eq!(
        agent_prs(&conn, "/other").unwrap(),
        [pr(Some(5), "elsewhere", &a.id)]
    );
    assert!(agent_prs(&conn, "/none").unwrap().is_empty());
}
