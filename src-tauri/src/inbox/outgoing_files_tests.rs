use std::os::unix::fs::PermissionsExt;

use super::*;

fn temporary_folder() -> PathBuf {
    std::env::temp_dir().join(format!("harness-outgoing-{}", uuid::Uuid::new_v4()))
}

#[test]
fn a_file_saved_in_parts_is_ready_under_the_name_the_recipient_sees_and_deleted_on_removal() {
    let files = OutgoingFiles::new(temporary_folder());
    let id = files.create("Signed lease.pdf", 5).unwrap();
    assert_eq!(files.ready(&id), Err("The attachment is not all on the Mac yet.".into()));
    files.add_part(&id, 0, b"abc").unwrap();
    files.add_part(&id, 3, b"de").unwrap();
    let (path, name) = files.ready(&id).unwrap();
    assert_eq!((std::fs::read(&path).unwrap(), name.as_str()), (b"abcde".to_vec(), "Signed lease.pdf"));
    assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
    files.remove(&id);
    assert!(!path.exists());
    assert_eq!(files.ready(&id), Err(GONE.into()));
}

#[test]
fn a_file_over_the_limit_is_refused_before_anything_is_written() {
    let folder = temporary_folder();
    let files = OutgoingFiles::new(folder.clone());
    assert_eq!(files.create("Site walkthrough.mov", LARGEST_FILE + 1), Err(TOO_LARGE.into()));
    assert!(!folder.exists());
    assert!(files.create("Just fits.mov", LARGEST_FILE).is_ok());
}

#[test]
fn parts_out_of_order_or_beyond_the_size_are_refused() {
    let files = OutgoingFiles::new(temporary_folder());
    let id = files.create("notes.txt", 3).unwrap();
    assert_eq!(files.add_part(&id, 1, b"a"), Err("Expected the part at byte 0, not 1.".into()));
    assert_eq!(files.add_part(&id, 0, b"abcd"), Err("The attachment is larger than it said.".into()));
    assert_eq!(files.add_part("../etc/passwd", 0, b"a"), Err(GONE.into()));
}

#[test]
fn files_left_by_an_earlier_run_are_deleted() {
    let folder = temporary_folder();
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("left-over"), b"old").unwrap();
    let files = OutgoingFiles::new(folder.clone());
    assert!(!folder.join("left-over").exists());
    assert_eq!(files.ready("left-over"), Err(GONE.into()));
}
