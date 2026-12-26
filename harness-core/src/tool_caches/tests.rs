use super::*;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

/// `TOOL_CACHES`' entry for `program`, with the limit `limit`.
fn cache_of(program: &str, limit: u64) -> ToolCache {
    let cache = TOOL_CACHES.into_iter().find(|c| c.program == program).unwrap();
    ToolCache { limit, ..cache }
}

/// A fresh folder for test `name` holding a cache folder with an 8 KB file in it, and a script standing in for the
/// program of `cache`: its folder arguments print the cache's folder and its clean arguments empty it, or fail when
/// `clean_fails`. Returns the PATH that finds it, and the cache's folder.
fn fake(cache: &ToolCache, name: &str, clean_fails: bool) -> (String, PathBuf) {
    let dir = std::env::temp_dir().join(format!("harness-tool-cache-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (bin, folder) = (dir.join("bin"), dir.join("cache"));
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("entry"), vec![1u8; 8192]).unwrap();
    let clean = if clean_fails { "echo 'permission denied' >&2; exit 1".to_string() } else { format!("rm -rf '{}'/*", folder.display()) };
    let (find, empty) = (cache.folder_args.join(" "), cache.clean_args.join(" "));
    let script = format!("#!/bin/sh\ncase \"$*\" in\n  '{find}') echo '{}' ;;\n  '{empty}') {clean} ;;\n  *) exit 2 ;;\nesac\n", folder.display());
    let program = bin.join(cache.program);
    std::fs::write(&program, script).unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    (format!("/nowhere:{}", bin.display()), folder)
}

#[test]
fn a_cache_over_the_limit_is_emptied() {
    for (program, title) in [("go", "Go build cache"), ("uv", "uv cache")] {
        let cache = cache_of(program, 1000);
        let (path, folder) = fake(&cache, &format!("over-{program}"), false);
        let said = cache.trim(&path).unwrap();
        assert!(said.starts_with(&format!("{title}: 0.0 GB, over 0 GB; emptied it")), "{said}");
        assert!(!folder.join("entry").exists());
    }
}

#[test]
fn a_cache_within_the_limit_stays() {
    for cache in TOOL_CACHES {
        let (path, folder) = fake(&cache, &format!("within-{}", cache.program), false);
        assert_eq!(cache.trim(&path), None);
        assert!(folder.join("entry").exists());
    }
}

#[test]
fn a_failed_clean_says_why() {
    let cache = cache_of("go", 1000);
    let (path, _) = fake(&cache, "fails", true);
    let said = cache.trim(&path).unwrap();
    assert!(said.contains("`go clean -cache` failed") && said.contains("permission denied"), "{said}");
}

#[test]
fn without_the_program_nothing_happens() {
    assert_eq!(cache_of("go", 0).trim("/nowhere"), None);
}
