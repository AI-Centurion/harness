use crate::commands::media_file_name;

#[test]
fn a_media_file_is_named_by_a_hash_not_the_senders_id() {
    let name = media_file_name("111@s.whatsapp.net", "../../evil");
    assert_eq!(name.len(), 64);
    assert!(name.chars().all(|c| c.is_ascii_hexdigit()));
    assert_ne!(name, media_file_name("111@s.whatsapp.net", "other"));
}
