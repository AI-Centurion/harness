use super::*;

#[test]
fn shallow_copy_clones_then_follows_the_remote_and_keeps_the_copy_when_it_is_gone() {
    let origin = repo("shallow-copy");
    let url = format!("file://{}", origin.display());
    let dest = origin.parent().unwrap().join("data/source");

    assert_eq!(shallow_copy(&url, &dest).unwrap(), dest);
    assert_eq!(std::fs::read_to_string(dest.join("a.txt")).unwrap(), "a\n");
    assert_eq!(git(&dest, &["rev-list", "--count", "HEAD"]), "1");

    commit(&origin, "b.txt", "b\n");
    std::fs::write(dest.join("a.txt"), "changed\n").unwrap();
    shallow_copy(&url, &dest).unwrap();
    assert_eq!(std::fs::read_to_string(dest.join("b.txt")).unwrap(), "b\n");
    assert_eq!(std::fs::read_to_string(dest.join("a.txt")).unwrap(), "a\n");

    std::fs::remove_dir_all(&origin).unwrap();
    assert_eq!(shallow_copy(&url, &dest).unwrap(), dest);
    assert_eq!(std::fs::read_to_string(dest.join("b.txt")).unwrap(), "b\n");
}

#[test]
fn shallow_copy_that_cannot_clone_leaves_nothing() {
    let root = repo("shallow-copy-fails").parent().unwrap().to_path_buf();
    let dest = root.join("source");
    std::fs::create_dir_all(dest.join("partial")).unwrap();
    assert!(shallow_copy(&format!("file://{}", root.join("missing").display()), &dest).is_err());
    assert!(!dest.exists());
}
