//! Photos and files against the stand-in: downloading a received one and sending one from a path (PROTOCOL.md 12
//! and 13.2).

use std::sync::Arc;

use serde_json::{Value, json};

use super::harness_side::{RunningHelper, TestFolder, linked_helper};
use super::stand_in::StandInGoogle;
use super::stand_in::records::{PHOTO_FILE_ID, PHOTO_KEY, made_up_inbox};
use crate::client::FILES_FOLDER;
use crate::crypto::file_pieces::{decrypt_file, encrypt_file};

const PHOTO: &[u8] = b"made-up photo content";

fn linked_with_photo(google: &Arc<StandInGoogle>, folder: &TestFolder) -> (RunningHelper, Value) {
    made_up_inbox(&mut google.phone());
    google.keep_upload(PHOTO_FILE_ID, encrypt_file(&PHOTO_KEY, PHOTO));
    let helper = linked_helper(google, folder);
    let update = helper.wait_for("the photo", |e| {
        e["messages"]
            .as_array()
            .is_some_and(|m| m.iter().any(|m| m["id"] == "m-photo"))
    });
    let photo = update["messages"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["id"] == "m-photo")
        .unwrap()
        .clone();
    (helper, photo)
}

fn download(helper: &mut RunningHelper, photo: &Value) -> Value {
    helper.ask(json!({"type": "download", "conversation": "conversation:c-alice", "message_id": "m-photo", "service_data": photo["service_data"]}))
}

#[test]
fn a_received_photo_is_downloaded_decrypted_into_the_files_folder() {
    let google = Arc::new(StandInGoogle::new());
    let folder = TestFolder::new();
    let (mut helper, photo) = linked_with_photo(&google, &folder);
    let answer = download(&mut helper, &photo);
    assert_eq!(answer.get("error"), None, "{answer}");
    let path = std::path::PathBuf::from(answer["file"].as_str().unwrap());
    assert_eq!(path.parent(), Some(folder.0.join(FILES_FOLDER).as_path()));
    assert_eq!(std::fs::read(&path).unwrap(), PHOTO);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }
    let again = download(&mut helper, &photo);
    assert_eq!(
        again["file"], answer["file"],
        "the kept file is given again"
    );
    helper.stop().unwrap();
}

#[test]
fn a_photo_missing_at_the_relay_is_an_error() {
    let google = Arc::new(StandInGoogle::new());
    let folder = TestFolder::new();
    let (mut helper, mut photo) = linked_with_photo(&google, &folder);
    let mut reference: Value =
        serde_json::from_str(photo["service_data"].as_str().unwrap()).unwrap();
    reference["file_id"] = json!("not-at-the-relay");
    photo["service_data"] = json!(reference.to_string());
    let answer = download(&mut helper, &photo);
    assert!(
        answer["error"].as_str().is_some_and(|e| !e.is_empty()),
        "{answer}"
    );
    assert!(
        !folder.0.join(FILES_FOLDER).exists()
            || std::fs::read_dir(folder.0.join(FILES_FOLDER))
                .unwrap()
                .next()
                .is_none()
    );
    helper.stop().unwrap();
}

#[test]
fn a_file_is_sent_from_its_path_encrypted_with_its_key_and_caption() {
    let google = Arc::new(StandInGoogle::new());
    let folder = TestFolder::new();
    let (mut helper, _) = linked_with_photo(&google, &folder);
    let elsewhere = TestFolder::new();
    std::fs::create_dir_all(&elsewhere.0).unwrap();
    let file = elsewhere.0.join("notes.txt");
    std::fs::write(&file, b"made-up notes").unwrap();
    let answer = helper.ask(json!({"type": "send_file", "conversation": "conversation:c-alice", "file": file, "text": "The notes"}));
    assert_eq!(answer.get("error"), None, "{answer}");
    let body = google.phone().sent[0].clone();
    let parts = body.message(3).messages(10);
    let sent_file = parts[0].message(3);
    assert_eq!(
        (sent_file.text(4), sent_file.text(14)),
        ("notes.txt".to_string(), "text/plain".to_string())
    );
    assert_eq!(parts[1].message(2).text(1), "The notes");
    let uploaded = google
        .upload(&sent_file.text(2))
        .expect("the file was uploaded");
    assert_eq!(
        decrypt_file(&sent_file.bytes(11), &uploaded).unwrap(),
        b"made-up notes"
    );
    let shown = helper.wait_for("the sent file", |e| {
        e["messages"]
            .as_array()
            .is_some_and(|m| m.iter().any(|m| m["file_name"] == "notes.txt"))
    });
    assert_eq!(shown["messages"][0]["text"], "The notes");
    helper.stop().unwrap();
}

#[test]
fn a_file_path_that_is_not_full_is_refused() {
    let google = Arc::new(StandInGoogle::new());
    let folder = TestFolder::new();
    let (mut helper, _) = linked_with_photo(&google, &folder);
    let answer = helper.ask(
        json!({"type": "send_file", "conversation": "conversation:c-alice", "file": "notes.txt"}),
    );
    assert_eq!(answer["error"], "Give the full path of the file to send.");
    helper.stop().unwrap();
}
