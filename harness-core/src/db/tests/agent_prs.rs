use super::*;

#[test]
fn lists_the_project_of_each_item_that_opened_a_pull_request_in_the_folder() {
    let conn = open(":memory:").unwrap();
    let (a, b) = (create_project(&conn, "a").unwrap(), create_project(&conn, "b").unwrap());
    add_project_context(&conn, &a.id, "/r").unwrap();
    add_project_context(&conn, &b.id, "/r").unwrap();
    let item = |p: &str, folder: Option<&str>, number: Option<i64>, branch: Option<&str>| {
        let id = add_queue_item(&conn, p, "t", &[], "s", false).unwrap().id;
        conn.execute("UPDATE queue_items SET pr_folder = ?2, pr_number = ?3, branch = ?4 WHERE id = ?1", params![id, folder, number, branch]).unwrap();
    };
    item(&b.id, Some("/r"), Some(103), Some("strict-mcp"));
    item(&a.id, None, None, Some("working"));
    item(&a.id, Some("/other"), Some(5), Some("elsewhere"));
    item(&b.id, None, None, None);
    let found = agent_prs(&conn, &["/r".into()]).unwrap();
    let pr = |number: Option<i64>, branch: &str, project: &str| AgentPr { number, branches: vec![branch.into()], project: project.into(), follow_up: false };
    assert_eq!(found, [pr(Some(103), "strict-mcp", &b.id), pr(None, "working", &a.id)]);
    assert_eq!(agent_prs(&conn, &["/other".into()]).unwrap(), [pr(Some(5), "elsewhere", &a.id)]);
    assert!(agent_prs(&conn, &["/none".into()]).unwrap().is_empty());
}

#[test]
fn a_conversation_that_moved_to_another_branch_keeps_both_from_either_clone() {
    let conn = open(":memory:").unwrap();
    let (crm, desk) = (create_project(&conn, "crm").unwrap(), create_project(&conn, "desk").unwrap());
    add_project_context(&conn, &crm.id, "/crm").unwrap();
    add_project_context(&conn, &desk.id, "/desk").unwrap();
    let id = add_queue_item(&conn, &desk.id, "t", &[], "s", false).unwrap().id;
    for branch in ["first", "second", "second"] {
        set_branch(&conn, id, branch).unwrap();
    }
    let opened = |number: Option<i64>, branches: &[&str]| AgentPr { number, branches: branches.iter().map(|b| b.to_string()).collect(), project: desk.id.clone(), follow_up: false };
    let clones = ["/crm".to_string(), "/desk".to_string()];
    assert_eq!(agent_prs(&conn, &clones).unwrap(), [opened(None, &["first", "second"])]);
    assert!(agent_prs(&conn, &clones[..1]).unwrap().is_empty());
    let item = read_item(&conn, id).unwrap();
    assert_eq!((item.branch.as_deref(), item.earlier_branches), (Some("second"), vec!["first".to_string()]));
    set_pr_folder(&conn, id, "/desk").unwrap();
    assert_eq!(agent_prs(&conn, &clones).unwrap(), [opened(None, &["first", "second"])]);
    // Its pull request is now in another repository: only its earlier branch can be one of this repository's.
    conn.execute("UPDATE queue_items SET pr_folder = '/site', pr_number = 7 WHERE id = ?1", [id]).unwrap();
    assert_eq!(agent_prs(&conn, &clones).unwrap(), [opened(None, &["first"])]);
    conn.execute("UPDATE queue_items SET kind = 'conflict' WHERE id = ?1", [id]).unwrap();
    assert!(agent_prs(&conn, &clones).unwrap()[0].follow_up);
}

#[test]
fn an_items_branches_go_with_it_and_a_branch_it_returns_to_is_not_an_earlier_one() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let id = add_queue_item(&conn, &p.id, "t", &[], "s", false).unwrap().id;
    for branch in ["first", "second", "first"] {
        set_branch(&conn, id, branch).unwrap();
    }
    assert_eq!(read_item(&conn, id).unwrap().earlier_branches, ["second"]);
    conn.execute("DELETE FROM queue_items WHERE id = ?1", [id]).unwrap();
    let left: i64 = conn.query_row("SELECT COUNT(*) FROM queue_item_branches", [], |r| r.get(0)).unwrap();
    assert_eq!(left, 0);
}
