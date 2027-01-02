//! Listing and reading what is in Google Drive.

use serde_json::json;

use super::super::drive::{children, find, get, read, recent, DriveItem, Kind};
use super::{file, with_google, DOC, FOLDER};

const SLIDES: &str = "application/vnd.google-apps.presentation";
const SHEET: &str = "application/vnd.google-apps.spreadsheet";

fn item(kind: Kind) -> DriveItem {
    DriveItem { id: "f".into(), name: "Launch".into(), kind, link: String::new(), owner: None, opened_at: None, modified_at: String::new() }
}

#[test]
fn recent_files_come_with_their_kind_and_owner() {
    let (mut mine, mut theirs) = (file("1", "Deck", SLIDES), file("2", "Prices", SHEET));
    mine["owners"] = json!([{ "displayName": "Jo", "me": true }]);
    theirs["owners"] = json!([{ "displayName": "Sam", "me": false }]);
    let calls = with_google(
        |_, _| json!({ "files": [mine, theirs, file("3", "Photo.jpg", "image/jpeg")] }),
        |g| {
            let found: Vec<_> = recent(g).unwrap().into_iter().map(|f| (f.kind, f.owner)).collect();
            assert_eq!(found, [(Kind::Slides, Some("you".into())), (Kind::Sheet, Some("Sam".into())), (Kind::File, None)]);
        },
    );
    assert!(calls[0].1.contains("orderBy=viewedByMeTime"), "{}", calls[0].1);
}

#[test]
fn a_pasted_link_gives_its_file_unless_harness_cannot_read_that_kind() {
    let link = "https://docs.google.com/document/d/abc/edit";
    let calls = with_google(|_, _| file("abc", "Plan", DOC), |g| assert_eq!(find(g, link).unwrap()[0].name, "Plan"));
    assert!(calls[0].1.contains("/files/abc?"), "{}", calls[0].1);
    with_google(|_, _| file("abc", "Form", "application/vnd.google-apps.form"), |g| assert!(get(g, "abc").unwrap_err().contains("cannot read this kind")));
}

#[test]
fn a_folder_over_one_page_is_listed_whole() {
    let answers = |_: &str, url: &str| if url.contains("pageToken=two") { json!({ "files": [file("2", "Old", FOLDER)] }) } else { json!({ "files": [file("1", "Plan", DOC)], "nextPageToken": "two" }) };
    with_google(answers, |g| assert_eq!(children(g, "top").unwrap().iter().map(|f| f.id.as_str()).collect::<Vec<_>>(), ["1", "2"]));
}

#[test]
fn each_kind_is_read_as_a_file_of_its_own_type() {
    for (kind, name, asked) in [(Kind::Doc, "Launch.md", "text%2Fmarkdown"), (Kind::Slides, "Launch.txt", "text%2Fplain"), (Kind::File, "Launch", "alt=media")] {
        let calls = with_google(|_, _| json!("text"), |g| assert_eq!(read(g, &item(kind)).unwrap(), [(name.to_string(), b"\"text\"".to_vec())]));
        assert!(calls[0].1.contains(asked), "{}", calls[0].1);
    }
    assert!(with_google(|_, _| json!("text"), |g| assert!(read(g, &item(Kind::Folder)).unwrap().is_empty())).is_empty());
}
