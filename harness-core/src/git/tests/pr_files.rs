use super::*;

#[test]
fn reference_ok_takes_commits_and_branches_only() {
    for r in ["0123abcd", "main", "feat/x-1_2.3"] {
        assert!(reference_ok(r), "{r}");
    }
    for r in [
        "", "a//b", "../main", "a/./b", "main?x=1", "a b", "/main", "main/",
    ] {
        assert!(!reference_ok(r), "{r}");
    }
}

#[test]
fn repo_path_ok_takes_paths_inside_the_repository_only() {
    for p in ["README.md", "docs/a b/c#1.md", "img/ü.png"] {
        assert!(repo_path_ok(p), "{p}");
    }
    for p in [
        "",
        "/etc/passwd",
        "a//b",
        "../x",
        "a/../b",
        "a/./b",
        "a\nb",
        "dir/",
    ] {
        assert!(!repo_path_ok(p), "{p:?}");
    }
}

#[test]
fn percent_encode_keeps_only_unreserved_characters() {
    assert_eq!(percent_encode("a-Z_0.~"), "a-Z_0.~");
    assert_eq!(
        percent_encode("a b#?{owner}/ü"),
        "a%20b%23%3F%7Bowner%7D%2F%C3%BC"
    );
}

#[test]
fn pull_request_files_refuse_bad_paths_and_types_before_gh_runs() {
    // A folder that does not exist: had `gh` run, the error would say so.
    let cwd = Path::new("/nonexistent-harness-test");
    assert_eq!(
        pull_request_text(cwd, "main", "../secret").unwrap_err(),
        "Not a file in this repository."
    );
    assert_eq!(
        pull_request_text(cwd, "a..b/..", "README.md").unwrap_err(),
        "Not a file in this repository."
    );
    assert_eq!(
        pull_request_file_image(cwd, "main", "logo.bmp").unwrap_err(),
        "Only PNG, JPEG, GIF, WebP and SVG files are shown."
    );
    assert_eq!(
        pull_request_file_image(cwd, "main", "/abs/logo.png").unwrap_err(),
        "Not a file in this repository."
    );
}
