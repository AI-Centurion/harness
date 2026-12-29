use super::*;

fn project_with_switch(on: Option<bool>) -> (Connection, String) {
    let conn = open(":memory:").unwrap();
    let id = create_project(&conn, "Billing").unwrap().id;
    if let Some(on) = on {
        set_setting(&conn, &dependabot_prs_key(&id), if on { "1" } else { "0" }).unwrap();
    }
    (conn, id)
}

fn stored_overrides(conn: &Connection, id: &str) -> Option<String> {
    get_setting(conn, &dependabot_overrides_key(id)).unwrap()
}

#[test]
fn a_folder_choice_unlike_the_project_switch_is_kept_with_the_other_folders_choices() {
    let (conn, id) = project_with_switch(None);
    set_folder_dependabot(&conn, &id, "/code/a", false).unwrap();
    set_folder_dependabot(&conn, &id, "/code/b", false).unwrap();
    assert_eq!(dependabot_overrides(&conn, &id).unwrap(), HashMap::from([("/code/a".to_string(), false), ("/code/b".to_string(), false)]));
}

#[test]
fn a_folder_choice_equal_to_the_project_switch_drops_only_that_folders_override() {
    let (conn, id) = project_with_switch(None);
    set_folder_dependabot(&conn, &id, "/code/a", false).unwrap();
    set_folder_dependabot(&conn, &id, "/code/b", false).unwrap();
    set_folder_dependabot(&conn, &id, "/code/a", true).unwrap();
    assert_eq!(stored_overrides(&conn, &id).as_deref(), Some(r#"{"/code/b":false}"#));
}

#[test]
fn with_the_project_switch_off_a_folder_turned_on_is_an_override_and_one_turned_off_is_none() {
    let (conn, id) = project_with_switch(Some(false));
    set_folder_dependabot(&conn, &id, "/code/a", true).unwrap();
    set_folder_dependabot(&conn, &id, "/code/b", false).unwrap();
    assert_eq!(stored_overrides(&conn, &id).as_deref(), Some(r#"{"/code/a":true}"#));
}

#[test]
fn the_project_switch_reads_off_only_when_saved_as_off() {
    let (conn, id) = project_with_switch(None);
    assert!(dependabot_prs(&conn, &id).unwrap());
    set_setting(&conn, &dependabot_prs_key(&id), "1").unwrap();
    assert!(dependabot_prs(&conn, &id).unwrap());
    set_setting(&conn, &dependabot_prs_key(&id), "0").unwrap();
    assert!(!dependabot_prs(&conn, &id).unwrap());
}

#[test]
fn overrides_that_are_not_a_json_map_read_as_none() {
    let (conn, id) = project_with_switch(None);
    assert!(dependabot_overrides(&conn, &id).unwrap().is_empty());
    set_setting(&conn, &dependabot_overrides_key(&id), "not json").unwrap();
    assert!(dependabot_overrides(&conn, &id).unwrap().is_empty());
}

#[test]
fn adding_a_folder_with_a_choice_saves_it_and_adding_it_again_returns_false() {
    let (conn, id) = project_with_switch(None);
    assert!(add_project_context_with_dependabot(&conn, &id, "/code/a", Some(false)).unwrap());
    assert!(!add_project_context_with_dependabot(&conn, &id, "/code/a", None).unwrap());
    assert_eq!(list_projects(&conn, false).unwrap()[0].project_contexts.iter().map(|f| f.path.as_str()).collect::<Vec<_>>(), ["/code/a"]);
    assert_eq!(stored_overrides(&conn, &id).as_deref(), Some(r#"{"/code/a":false}"#));
}

#[test]
fn adding_a_folder_with_no_choice_saves_none() {
    let (conn, id) = project_with_switch(None);
    assert!(add_project_context_with_dependabot(&conn, &id, "/code/a", None).unwrap());
    assert_eq!(stored_overrides(&conn, &id), None);
}
