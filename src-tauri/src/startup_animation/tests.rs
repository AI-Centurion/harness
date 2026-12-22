use super::*;

#[test]
fn an_update_skips_the_animation_for_one_start() {
    let dir =
        std::env::temp_dir().join(format!("harness-startup-animation-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    assert!(!take_marker(&dir), "a start by the user");
    leave_marker(&dir).unwrap();
    assert!(take_marker(&dir), "the restart after an update");
    assert!(!take_marker(&dir), "the next start by the user");
    std::fs::remove_dir_all(dir).unwrap();
}
