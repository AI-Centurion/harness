use super::*;

#[test]
fn the_slack_project_is_made_hidden_once_and_found_again() {
    let conn = open(":memory:").unwrap();
    let shown = create_project(&conn, "p").unwrap();
    let slack = slack_project(&conn).unwrap();
    assert_eq!((slack.name.as_str(), slack.hidden, slack.archived), (SLACK_PROJECT, true, false));
    assert_eq!(slack_project(&conn).unwrap().id, slack.id);
    let ids = |ps: Vec<Project>| ps.into_iter().map(|p| p.id).collect::<Vec<_>>();
    assert_eq!(ids(visible_projects(&conn, true).unwrap()), vec![shown.id.clone()]);
    assert!(ids(list_projects(&conn, false).unwrap()).contains(&slack.id));
}

#[test]
fn a_shown_project_named_slack_is_not_taken_for_the_hidden_one() {
    let conn = open(":memory:").unwrap();
    let mine = create_project(&conn, SLACK_PROJECT).unwrap();
    assert!(!mine.hidden);
    assert_ne!(slack_project(&conn).unwrap().id, mine.id);
}
