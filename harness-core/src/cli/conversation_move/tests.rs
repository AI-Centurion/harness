use std::path::PathBuf;

use super::*;
use crate::identifier;

fn args(words: &[&str]) -> Vec<String> {
    words.iter().map(|w| w.to_string()).collect()
}

/// A home folder with the app's database: projects "Alpha" and "Beta", a conversation in Alpha running in pane `%1`,
/// and a queue worker in pane `%2`; the home, the two projects' ids and the conversation's id.
fn move_home(label: &str) -> (PathBuf, [String; 2], i64) {
    let home = std::env::temp_dir().join(format!(
        "harness-conversation-move-{label}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&home);
    let data = home.join(format!("Library/Application Support/{}", identifier()));
    std::fs::create_dir_all(&data).unwrap();
    let conn = db::open(data.join("harness.db").to_str().unwrap()).unwrap();
    let ids = ["Alpha", "Beta"].map(|n| db::create_project(&conn, n).unwrap().id);
    let talk = db::add_conversation(&conn, &ids[0], "Look into it", &[], "")
        .unwrap()
        .id;
    db::set_talking(&conn, talk, "%1", "s1", "opus").unwrap();
    let worker = db::add_queue_item(&conn, &ids[0], "Fix it", &[], "s", false)
        .unwrap()
        .id;
    conn.execute(
        "UPDATE queue_items SET state = 'working', worker_pane = '%2' WHERE id = ?1",
        [worker],
    )
    .unwrap();
    (home, ids, talk)
}

fn moves_in(home: &std::path::Path) -> Vec<db::PendingMove> {
    db::pending_moves(&app_db_in(home.to_str().unwrap()).unwrap()).unwrap()
}

#[test]
fn conversation_move_records_the_move_by_project_name_or_id() {
    let (home, [_, beta], talk) = move_home("ok");
    let said = conversation_move_in(home.to_str(), Some("%1"), &args(&["beta"])).unwrap();
    assert_eq!(said, "Harness moves this conversation to Beta within a few seconds: it starts a new conversation there that picks up from this one, then ends this one.");
    assert_eq!(
        moves_in(&home),
        [db::PendingMove {
            item_id: talk,
            project_id: beta.clone()
        }]
    );
    assert!(conversation_move_in(home.to_str(), Some("%1"), &args(&[&beta])).is_ok());
    assert_eq!(moves_in(&home).len(), 1);
}

#[test]
fn conversation_move_refuses_its_own_project_and_an_unknown_one() {
    let (home, [alpha, _], _) = move_home("own");
    assert_eq!(
        conversation_move_in(home.to_str(), Some("%1"), &args(&[&alpha])),
        Err("This conversation is already in Alpha.".into())
    );
    assert!(
        conversation_move_in(home.to_str(), Some("%1"), &args(&["Gamma"]))
            .unwrap_err()
            .starts_with("No project is named Gamma.")
    );
    assert_eq!(moves_in(&home), []);
}

#[test]
fn conversation_move_refuses_a_worker_an_unknown_pane_and_a_caller_outside_harness() {
    let (home, ..) = move_home("refused");
    let not_talk = Err(
        "This pane is not a Harness conversation: only a conversation can move to another project."
            .to_string(),
    );
    assert_eq!(
        conversation_move_in(home.to_str(), Some("%2"), &args(&["Beta"])),
        not_talk
    );
    assert_eq!(
        conversation_move_in(home.to_str(), Some("%9"), &args(&["Beta"])),
        not_talk
    );
    assert_eq!(
        conversation_move_in(home.to_str(), None, &args(&["Beta"])),
        Err("Not run by Harness: only a Harness conversation can move to another project.".into())
    );
    assert_eq!(moves_in(&home), []);
}

#[test]
fn conversation_move_says_how_to_use_it_and_needs_home_and_the_database() {
    assert_eq!(
        conversation_move(&[]),
        Err("Usage: harness-command conversation move <project name or id>".into())
    );
    assert_eq!(
        conversation_move_in(Some("/h"), Some("%1"), &args(&["a", "b"])),
        Err("Usage: harness-command conversation move <project name or id>".into())
    );
    assert_eq!(
        conversation_move_in(None, Some("%1"), &args(&["a"])),
        Err("HOME is not set.".into())
    );
    let home = std::env::temp_dir().join(format!(
        "harness-conversation-move-nodb-{}",
        std::process::id()
    ));
    assert!(
        conversation_move_in(home.to_str(), Some("%1"), &args(&["a"]))
            .unwrap_err()
            .starts_with("Could not open")
    );
}
