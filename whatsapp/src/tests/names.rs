use std::path::PathBuf;

use whatsapp_rust::Jid;

use crate::names::{placeholder_name, Names};

fn names_file(test: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("harness-whatsapp-names-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder.join("names.json")
}

#[test]
fn a_placeholder_is_the_number_or_says_it_is_unknown() {
    assert_eq!(placeholder_name(&Jid::pn("447700900123")), "+447700900123");
    assert_eq!(placeholder_name(&Jid::lid("12345")), "Unknown number");
}

#[test]
fn the_saved_name_wins_over_the_chosen_one_and_both_are_kept() {
    let file = names_file("saved");
    let ann = Jid::pn("111");
    let names = Names::open(file.clone());
    assert!(names.person(&ann, "").placeholder);
    assert_eq!(names.person(&ann, "Annie").name, "Annie");
    names.save(&ann, "Ann Lee");
    assert_eq!(names.person(&ann, "Annie").name, "Ann Lee");
    let reopened = Names::open(file);
    assert_eq!(reopened.person(&ann, "").name, "Ann Lee");
    assert_eq!(reopened.everyone().len(), 1);
}

#[test]
fn a_name_that_cannot_be_written_down_is_still_known_until_the_helper_ends() {
    let file = names_file("unwritable");
    std::fs::create_dir_all(&file).unwrap();
    let names = Names::open(file);
    names.save(&Jid::pn("111"), "Ann");
    assert_eq!(names.person(&Jid::pn("111"), "").name, "Ann");
}

#[test]
fn each_change_is_written_down_at_once() {
    let file = names_file("each-change");
    let ann = Jid::pn("111");
    let names = Names::open(file.clone());
    names.save(&ann, "Ann");
    std::fs::remove_file(&file).unwrap();
    names.save(&ann, "Ann");
    assert!(!file.exists(), "nothing changed, so nothing is written");
    names.save(&ann, "Ann Lee");
    assert_eq!(Names::open(file).person(&ann, "").name, "Ann Lee");
}
