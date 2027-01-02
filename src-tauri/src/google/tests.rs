use std::cell::RefCell;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use super::api::{answer, config, Body, CallError, Google, Request};
use super::copies::{self, file_name, files_in, free_path};
use super::drive::{self, csv, id_in_link, Kind};
use super::{account, choose_client_secret, contacts, sign_in, token, CONTACTS, DRIVE, DRIVE_AND_CONTACTS, GMAIL};
use crate::{db, workspace};

mod calls;
mod drive_reading;

/// Runs `test` with calls that `answers` replies to, by method and address; returns each call's method, address and body.
pub(super) fn with_google(answers: impl Fn(&str, &str) -> Value, test: impl FnOnce(&Google)) -> Vec<(&'static str, String, Value)> {
    let calls = RefCell::new(Vec::new());
    let send = |r: &Request| {
        let body = if let Body::Json(body) = &r.body { body.clone() } else { Value::Null };
        calls.borrow_mut().push((r.method, r.url.clone(), body));
        Ok(answers(r.method, &r.url).to_string().into_bytes())
    };
    test(&Google { token: "t".into(), send: &send });
    calls.into_inner()
}

pub(super) fn file(id: &str, name: &str, kind: &str) -> Value {
    json!({ "id": id, "name": name, "mimeType": kind, "webViewLink": format!("https://drive.google.com/{id}"), "modifiedTime": "2027-01-01T00:00:00Z" })
}
pub(super) const DOC: &str = "application/vnd.google-apps.document";
pub(super) const FOLDER: &str = "application/vnd.google-apps.folder";

#[test]
fn a_request_carries_its_token_on_standard_input_and_a_refusal_gives_googles_reason() {
    let request = Request { method: "PATCH", url: "https://x.test/a".into(), token: Some("t".into()), body: Body::Json(json!({ "a": "\"" })) };
    let written = config(&request);
    assert!(written.contains("Authorization: Bearer t") && written.contains("request = PATCH") && written.contains("=https"), "{written}");
    assert_eq!(answer(b"{\"a\":\n1}\n200".to_vec()).unwrap(), b"{\"a\":\n1}");
    assert_eq!(answer(b"{\"error\":{\"message\":\"No such file\"}}\n404".to_vec()).unwrap_err(), CallError::NotFound("Google refused this: No such file".into()));
    assert_eq!(answer(b"<html>\n500".to_vec()).unwrap_err(), CallError::Other("Google refused this: error 500".into()));
    assert!(matches!(answer(b"{\"error\":\"invalid_grant\"}\n400".to_vec()), Err(CallError::SignInEnded(_))));
}

#[test]
fn a_sign_in_needs_both_permissions_and_a_renewal_keeps_the_refresh_token() {
    assert!(sign_in::check_scopes(&DRIVE_AND_CONTACTS, &[DRIVE.into(), CONTACTS.into()]).is_ok());
    assert!(sign_in::check_scopes(&DRIVE_AND_CONTACTS, &[DRIVE.into()]).unwrap_err().contains("your contacts"));
    let page = sign_in::consent_page(&DRIVE_AND_CONTACTS, "http://localhost:1/google", "s", "c");
    assert!(page.contains("access_type=offline") && page.contains("code_challenge=c") && page.contains("state=s"), "{page}");
    assert_eq!(token::tokens(&json!({ "access_token": "a", "expires_in": 3599 })).unwrap().refresh, None);
    assert!(token::tokens(&json!({})).is_err());
}

#[test]
fn gmail_asks_for_email_only_and_shares_an_account_only_with_the_same_address() {
    let page = sign_in::consent_page(&GMAIL, "http://localhost:1/google", "s", "c");
    assert!(page.contains("gmail.modify") && !page.contains("drive") && !page.contains("contacts"), "{page}");
    let c = db::open(":memory:").unwrap();
    let save = |s, email: &str| account::save(&c, s, &account::Account { email: email.into(), expires_at: 0 }).unwrap();
    assert!(!sign_in::shares_account(&c, &GMAIL).unwrap());
    save(&GMAIL, "jo@acme.test");
    assert!(!sign_in::shares_account(&c, &GMAIL).unwrap());
    save(&DRIVE_AND_CONTACTS, "sam@acme.test");
    assert!(!sign_in::shares_account(&c, &GMAIL).unwrap());
    save(&DRIVE_AND_CONTACTS, "jo@acme.test");
    assert!(sign_in::shares_account(&c, &GMAIL).unwrap());
}

#[test]
fn the_built_in_client_secret_wins_over_the_keychains_and_an_empty_one_does_not_count() {
    let in_keychain = || Some("keychain".to_string());
    assert_eq!(choose_client_secret(Some("built in"), in_keychain).unwrap(), "built in");
    assert_eq!(choose_client_secret(Some(""), in_keychain).unwrap(), "keychain");
    assert!(choose_client_secret(None, || None).is_err());
}

#[test]
fn a_contact_with_the_number_is_renamed_and_a_new_number_is_added() {
    let people = json!({ "connections": [
        { "resourceName": "people/c1", "etag": "e", "metadata": { "sources": [] }, "phoneNumbers": [{ "value": "07700 900123", "canonicalForm": "+447700900123" }] },
    ] });
    let answers = |method: &str, _: &str| if method == "GET" { people.clone() } else { json!({}) };
    let calls = with_google(answers, |g| contacts::save_name(g, "+447700900123", "Jo").unwrap());
    assert!(calls[1].0 == "PATCH" && calls[1].1.contains("people/c1:updateContact?updatePersonFields=names"));
    assert_eq!(calls[1].2["names"], json!([{ "unstructuredName": "Jo" }]));
    let calls = with_google(answers, |g| contacts::save_name(g, "+15550100", "Al").unwrap());
    assert!(calls[1].0 == "POST" && calls[1].1.ends_with("people:createContact"));
    assert_eq!(calls[1].2["phoneNumbers"], json!([{ "value": "+15550100" }]));
}

#[test]
fn a_link_finds_its_file_and_other_text_is_searched_as_a_name() {
    assert_eq!(id_in_link("https://docs.google.com/document/d/1a-B_c/edit?tab=t.0").as_deref(), Some("1a-B_c"));
    assert_eq!(id_in_link("https://drive.google.com/drive/u/0/folders/9z?usp=sharing").as_deref(), Some("9z"));
    assert_eq!(id_in_link("https://drive.google.com/open?id=7").as_deref(), Some("7"));
    assert_eq!(id_in_link("https://example.com/d/1"), None);
    let form = file("f", "Form", "application/vnd.google-apps.form");
    let calls = with_google(
        |_, _| json!({ "files": [file("1", "Jo's plan", DOC), form] }),
        |g| {
            let found = drive::find(g, "Jo's").unwrap();
            assert_eq!(found.iter().map(|f| (f.name.as_str(), f.kind)).collect::<Vec<_>>(), [("Jo's plan", Kind::Doc)]);
        },
    );
    assert!(calls[0].1.contains(&crate::oauth::encode("name contains 'Jo\\'s'")), "{}", calls[0].1);
}

#[test]
fn a_folder_is_copied_with_the_files_in_its_folders_until_there_are_too_many() {
    let folder = drive::DriveItem { id: "top".into(), name: "Launch".into(), kind: Kind::Folder, link: String::new(), owner: None, opened_at: None, modified_at: String::new() };
    with_google(
        |_, url| if url.contains("top") { json!({ "files": [file("1", "Plan", DOC), file("sub", "Q1/Q2", FOLDER)] }) } else { json!({ "files": [file("2", "Notes", DOC)] }) },
        |g| {
            let files = files_in(g, &folder).unwrap();
            let paths: Vec<_> = files.iter().map(|f| (f.folder.clone(), f.item.name.as_str())).collect();
            assert_eq!(paths, [(PathBuf::new(), "Plan"), (PathBuf::from("Q1-Q2"), "Notes")]);
        },
    );
    let many: Vec<Value> = (0..201).map(|n| file(&n.to_string(), "x", DOC)).collect();
    with_google(|_, _| json!({ "files": many }), |g| assert!(files_in(g, &folder).unwrap_err().contains("more than 200 files")));
}

#[test]
fn each_sheet_is_read_as_a_csv_file_of_its_own() {
    let sheet = drive::DriveItem { id: "s".into(), name: "Prices".into(), kind: Kind::Sheet, link: String::new(), owner: None, opened_at: None, modified_at: String::new() };
    with_google(
        |_, url| if url.contains("/values/") { json!({ "values": [["a", "b,c"], [1, "say \"hi\""]] }) } else { json!({ "sheets": [{ "properties": { "title": "UK" } }, { "properties": { "title": "US" } }] }) },
        |g| {
            let files = drive::read(g, &sheet).unwrap();
            assert_eq!(files.iter().map(|f| f.0.as_str()).collect::<Vec<_>>(), ["Prices - UK.csv", "Prices - US.csv"]);
            assert_eq!(String::from_utf8_lossy(&files[0].1), "a,\"b,c\"\n1,\"say \"\"hi\"\"\"\n");
        },
    );
    assert_eq!(csv(&Value::Null), "");
}

pub(super) fn temporary_home() -> PathBuf {
    let home = std::env::temp_dir().join(format!("harness-google-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&home).unwrap();
    home
}

#[test]
fn names_become_safe_file_names_that_do_not_clash() {
    assert_eq!(file_name("../a/b"), "-a-b");
    assert_eq!(file_name(" .. "), "Untitled");
    let home = temporary_home();
    std::fs::write(home.join("Plan.md"), "").unwrap();
    assert_eq!(free_path(&home, "Plan.md"), home.join("Plan 2.md"));
}

fn add_row(c: &rusqlite::Connection, project: &str, path: &Path) {
    let path = path.to_string_lossy();
    c.execute("INSERT INTO google_drive_copies (path, project_id, file_id, listing) VALUES (?1, ?2, 'f', '')", [path.as_ref(), project]).unwrap();
}

/// Taking a repository or folder off a project must never delete it, whatever the table of copies says.
#[test]
fn only_a_drive_copy_is_deleted_from_disk() {
    let c = db::open(":memory:").unwrap();
    copies::create_table(&c).unwrap();
    let home = temporary_home();
    let project = workspace::ensure(&home, "p").unwrap();
    let (copy, clone, outside) = (project.join("google-drive/Plan"), project.join("repository"), home.join("code"));
    for folder in [&copy, &clone, &outside] {
        std::fs::create_dir_all(folder).unwrap();
        copies::forget(&c, &home, &folder.to_string_lossy()).unwrap();
        assert!(folder.exists(), "a folder with no row stays");
    }
    add_row(&c, "p", &copy);
    copies::forget(&c, &home, &copy.to_string_lossy()).unwrap();
    assert!(!copy.exists());
    let link = project.join("google-drive/link");
    std::os::unix::fs::symlink(&outside, &link).unwrap();
    for folder in [&clone, &outside, &project.join("google-drive"), &link] {
        add_row(&c, "p", folder);
        assert!(copies::forget(&c, &home, &folder.to_string_lossy()).is_err());
        assert!(folder.exists(), "{} stays", folder.display());
    }
}
