//! A look at a source: the time of the last look, and the items it finds saved as comment threads.

use std::sync::Mutex;

use super::*;
use crate::db::ThreadComment;

const KEY: &str = "comment_threads_test_seen";

fn memory_db() -> Db {
    Mutex::new(db::open(":memory:").unwrap())
}

fn last_look(db: &Db) -> Option<String> {
    with_db(db, |c| db::get_setting(c, KEY)).unwrap()
}

fn item(comment_at: &str) -> FoundItem {
    let comment = ThreadComment { id: "1".into(), author: "ana".into(), mine: false, body: "Hi".into(), url: "u".into(), created_at: comment_at.into() };
    FoundItem { source: db::GITHUB.into(), place: "acme/app".into(), item: "7".into(), kind: "issue".into(), title: "Crash".into(), url: "u".into(), comments: vec![comment] }
}

#[test]
fn the_first_look_notes_the_time_and_a_later_one_gets_it_and_saves_the_new_items() {
    let db = memory_db();
    let mut asked = vec![];
    look(&db, KEY, |since| {
        asked.push(since.map(String::from));
        Ok(Some(vec![]))
    })
    .unwrap();
    let first = last_look(&db).unwrap();
    look(&db, KEY, |since| {
        asked.push(since.map(String::from));
        Ok(Some(vec![("p".to_string(), item("2999-01-01T00:00:00.000Z")), ("p".to_string(), item("2000-01-01T00:00:00.000Z"))]))
    })
    .unwrap();
    assert_eq!(asked, [None, Some(first.clone())]);
    assert!(last_look(&db).unwrap() >= first);
    let threads = with_db(&db, db::open_comment_threads).unwrap();
    assert_eq!(threads.iter().map(|t| (t.project.as_str(), t.item.as_str(), t.read_at.as_deref())).collect::<Vec<_>>(), [("p", "7", Some(first.as_str()))]);
}

#[test]
fn an_item_found_on_the_first_look_is_compared_with_now() {
    let db = memory_db();
    look(&db, KEY, |_| Ok(Some(vec![("p".to_string(), item("2000-01-01T00:00:00.000Z"))]))).unwrap();
    assert!(with_db(&db, db::open_comment_threads).unwrap().is_empty());
    look(&db, "other_seen", |_| Ok(Some(vec![("p".to_string(), item("2999-01-01T00:00:00.000Z"))]))).unwrap();
    assert_eq!(with_db(&db, db::open_comment_threads).unwrap().len(), 1);
}

#[test]
fn a_source_not_connected_or_failing_leaves_the_last_look_as_it_is() {
    let db = memory_db();
    look(&db, KEY, |_| Ok(None)).unwrap();
    assert_eq!(last_look(&db), None);
    assert_eq!(look(&db, KEY, |_| Err("GitHub is down".to_string())).unwrap_err(), "GitHub is down");
    assert_eq!(last_look(&db), None);
}
