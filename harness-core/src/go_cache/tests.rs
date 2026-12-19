use super::*;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

/// A fresh folder for test `name` holding a cache folder with an 8 KB file in it, and a `go` standing in for the real
/// one: `go env GOCACHE` names the cache, `go clean -cache` empties it, or fails when `clean_fails`. Returns the PATH
/// that finds it, and the cache.
fn fake_go(name: &str, clean_fails: bool) -> (String, PathBuf) {
    let dir = std::env::temp_dir().join(format!("harness-go-cache-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (bin, cache) = (dir.join("bin"), dir.join("go-build"));
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::create_dir_all(&cache).unwrap();
    std::fs::write(cache.join("entry"), vec![1u8; 8192]).unwrap();
    let clean = if clean_fails {
        "echo 'permission denied' >&2; exit 1".to_string()
    } else {
        format!("rm -rf '{}'/*", cache.display())
    };
    let script = format!(
        "#!/bin/sh\ncase \"$1\" in\n  env) echo '{}' ;;\n  clean) {clean} ;;\nesac\n",
        cache.display()
    );
    std::fs::write(bin.join("go"), script).unwrap();
    std::fs::set_permissions(bin.join("go"), std::fs::Permissions::from_mode(0o755)).unwrap();
    (format!("/nowhere:{}", bin.display()), cache)
}

#[test]
fn a_cache_over_the_limit_is_emptied() {
    let (path, cache) = fake_go("over", false);
    let said = trim(&path, 1000).unwrap();
    assert!(
        said.starts_with("Go build cache: 0.0 GB, over 0 GB; emptied it"),
        "{said}"
    );
    assert!(!cache.join("entry").exists());
}

#[test]
fn a_cache_within_the_limit_stays() {
    let (path, cache) = fake_go("within", false);
    assert_eq!(trim(&path, LIMIT), None);
    assert!(cache.join("entry").exists());
}

#[test]
fn a_failed_clean_says_why() {
    let (path, _) = fake_go("fails", true);
    let said = trim(&path, 1000).unwrap();
    assert!(
        said.contains("`go clean -cache` failed") && said.contains("permission denied"),
        "{said}"
    );
}

#[test]
fn without_go_nothing_happens() {
    assert_eq!(trim("/nowhere", 0), None);
}
