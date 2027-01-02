use std::path::PathBuf;

use crate::old_session::{remove_go_session, remove_if_present, SESSION_FILE};

fn folder(test: &str, files: &[&str]) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("harness-whatsapp-old-session-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    for f in files {
        std::fs::write(folder.join(f), "x").unwrap();
    }
    folder
}

#[test]
fn a_go_session_alone_is_removed_and_asks_for_a_new_link() {
    let folder = folder("alone", &["session.db", "session.db-wal"]);
    assert!(remove_go_session(&folder));
    assert!(!folder.join("session.db").exists() && !folder.join("session.db-wal").exists());
}

#[test]
fn a_go_session_beside_a_new_one_is_only_removed() {
    let folder = folder("beside", &["session.db", SESSION_FILE]);
    assert!(!remove_go_session(&folder));
    assert!(!folder.join("session.db").exists() && folder.join(SESSION_FILE).exists());
}

#[test]
fn no_go_session_asks_for_nothing() {
    assert!(!remove_go_session(&folder("none", &[])));
}

#[test]
fn a_file_that_cannot_be_removed_does_not_stop_the_new_link() {
    let folder = folder("stuck", &["session.db"]);
    std::fs::create_dir_all(folder.join("session.db-wal").join("inside")).unwrap();
    assert!(remove_go_session(&folder));
    assert!(folder.join("session.db-wal").exists());
}

#[test]
fn only_the_go_session_itself_asks_for_a_new_link() {
    assert!(remove_go_session(&folder("main-file", &["session.db"])));
    assert!(!remove_go_session(&folder("side-file", &["session.db-wal"])));
}

#[test]
fn removing_a_file_already_gone_is_no_error_but_a_folder_in_its_place_is() {
    let folder = folder("remove", &[]);
    assert!(remove_if_present(&folder.join("gone")).is_ok());
    std::fs::create_dir(folder.join("in-place")).unwrap();
    assert!(remove_if_present(&folder.join("in-place")).is_err());
}
