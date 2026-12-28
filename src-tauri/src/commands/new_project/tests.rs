use super::*;
use std::path::PathBuf;

/// A new empty folder of this test's own, `name` in its name.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("harness-new-project-test-{name}-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A database with its tables, and the folders location set to `location`.
fn memory_db(location: &str) -> Connection {
    let c = db::open(":memory:").unwrap();
    db::set_setting(&c, "folders_location", location).unwrap();
    c
}

#[test]
fn the_places_are_the_folders_location_then_each_added_place_once() {
    let other = scratch("place").to_string_lossy().into_owned();
    let c = memory_db("~/src");
    save_place(&c, &other).unwrap();
    save_place(&c, &other).unwrap();
    assert_eq!(places(&c).unwrap(), vec!["~/src".to_string(), other]);
}

#[test]
fn a_place_must_be_a_folder() {
    let c = memory_db("~/src");
    assert_eq!(save_place(&c, "/no/such/folder"), Err("/no/such/folder is not a folder.".into()));
    assert_eq!(places(&c).unwrap(), vec!["~/src".to_string()]);
}

#[test]
fn a_saved_list_that_is_not_json_leaves_only_the_folders_location() {
    let c = memory_db("~/src");
    db::set_setting(&c, FOLDER_PLACES, "not json").unwrap();
    assert_eq!(places(&c).unwrap(), vec!["~/src".to_string()]);
}

#[test]
fn a_new_folder_is_made_directly_inside_one_of_the_places() {
    let home = scratch("home");
    let location = home.join("src");
    std::fs::create_dir(&location).unwrap();
    let location = location.canonicalize().unwrap().to_string_lossy().into_owned();
    let path = new_folder(&home, std::slice::from_ref(&location), &location, " recipes ").unwrap();
    assert_eq!(path, format!("{location}/recipes"));
    assert!(Path::new(&path).is_dir());
}

#[test]
fn a_new_folder_needs_a_listed_place_and_a_name_without_a_slash() {
    let home = scratch("unlisted");
    let places = vec!["/src".to_string()];
    assert_eq!(new_folder(&home, &places, "/elsewhere", "x"), Err("/elsewhere is not one of the places folders are added from.".into()));
    assert_eq!(new_folder(&home, &places, "/src", "a/b"), Err("\"a/b\" cannot be a new folder's name: it must not hold a /.".into()));
}

#[test]
fn a_saved_list_that_repeats_the_folders_location_lists_it_once() {
    let c = memory_db("~/src");
    db::set_setting(&c, FOLDER_PLACES, r#"["~/src","/work"]"#).unwrap();
    assert_eq!(places(&c).unwrap(), vec!["~/src".to_string(), "/work".to_string()]);
}

#[test]
fn a_place_lists_its_visible_folders_by_name_and_no_files() {
    let home = scratch("listing");
    let place = home.join("src");
    for folder in ["beta", "Alpha", ".hidden"] {
        std::fs::create_dir_all(place.join(folder)).unwrap();
    }
    std::fs::write(place.join("notes.txt"), "").unwrap();
    let folders = serde_json::to_value(list_folders(&home, "~/src").unwrap()).unwrap();
    let place = place.to_string_lossy();
    assert_eq!(
        folders,
        serde_json::json!([
            { "name": "Alpha", "path": format!("{place}/Alpha") },
            { "name": "beta", "path": format!("{place}/beta") },
        ])
    );
}

#[test]
fn a_place_that_cannot_be_read_says_which() {
    let home = scratch("missing");
    let error = list_folders(&home, "~/gone").err().unwrap();
    assert!(error.starts_with("Could not read ~/gone: "), "{error}");
    assert!(!error.contains("System Settings"), "{error}");
}

#[cfg(unix)]
#[test]
fn a_place_refused_by_its_permissions_says_where_to_allow_it() {
    use std::os::unix::fs::PermissionsExt;
    let home = scratch("refused");
    let place = home.join("locked");
    std::fs::create_dir(&place).unwrap();
    std::fs::set_permissions(&place, std::fs::Permissions::from_mode(0o000)).unwrap();
    let error = list_folders(&home, "~/locked").err().unwrap();
    std::fs::set_permissions(&place, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert!(error.ends_with(" On the Mac, allow it in System Settings > Privacy & Security > Files and Folders > Harness."), "{error}");
}

#[test]
fn an_added_place_outlives_a_change_of_the_folders_location() {
    let other = scratch("kept").to_string_lossy().into_owned();
    let c = memory_db("~/src");
    save_place(&c, &other).unwrap();
    db::set_setting(&c, "folders_location", "~/code").unwrap();
    assert_eq!(places(&c).unwrap(), vec!["~/code".to_string(), other]);
}
