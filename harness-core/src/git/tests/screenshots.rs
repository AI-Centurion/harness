//! Which pull requests lack screenshots: they change interface files, with no picture and no valid reason.

use serde_json::json;

use super::super::description_screenshots::shows_or_explains;
use super::super::screenshots::is_ui_file;
use super::pr_diff::gh_repo;
use super::*;

const PICTURE: &str = "![after](https://github.com/o/r/blob/pr-images/1-a-1-after.png?raw=true)";
const FAILED: &str = "No screenshots: the attempt failed.\nCommand: harness-command screenshot http://localhost:1 a.png\nError: connection refused";

#[test]
fn an_interface_file_is_known_by_its_extension_in_any_project() {
    for path in ["src/story.tsx", "src/App.tsx", "web/Home.vue", "app/page.SVELTE", "styles/main.scss", "templates/index.html", "Views/Home.cshtml", "Main.storyboard"] {
        assert!(is_ui_file(path), "{path}");
    }
    for path in ["src/main.rs", "README.md", "Makefile", "api/server.ts", "src/App.test.tsx", "src/Button.stories.tsx", "src/__tests__/App.tsx", "e2e/page.html", "src/types.gen.tsx", "dist/index.html"] {
        assert!(!is_ui_file(path), "{path}");
    }
}

#[test]
fn a_picture_in_the_description_shows_the_change() {
    for shown in [
        PICTURE,
        "| before | after |\n|---|---|\n| ![b](https://github.com/user-attachments/assets/1) | |",
        r#"<img width="300" src="https://github.com/user-attachments/assets/1">"#,
        "<IMG src='https://example.com/a.png' alt='x'>",
        "<img src=https://example.com/a.png >",
    ] {
        assert!(shows_or_explains(shown), "{shown}");
    }
}

#[test]
fn each_valid_reason_stands_in_for_a_picture() {
    for reason in [
        "Fixes a crash.\n\nNo screenshots: nothing on screen changed.",
        "- **No screenshots:** nothing on screen changed",
        FAILED,
        "1. Change\n\n    No screenshots: nothing on screen changed.",
        "<!-- a -->No screenshots: nothing on screen changed.",
    ] {
        assert!(shows_or_explains(reason), "{reason}");
    }
}

#[test]
fn anything_else_leaves_the_pull_request_without_screenshots() {
    for lacking in [
        "",
        "I could not take a screenshot: the runner cannot upload images.",
        "No screenshots: the attempt failed.",
        "No screenshots: the attempt failed.\nCommand: npm run mock",
        "No screenshots: the attempt failed.\nCommand: npm run mock\nError:",
        "![CI](https://github.com/o/r/actions/workflows/check.yml/badge.svg)",
        "![build](https://img.shields.io/badge/build-passing)",
        "![after](after.png)",
        "[after](https://example.com/after.png)",
        "<!-- No screenshots: nothing on screen changed. -->",
        "<!-- ![after](https://example.com/after.png)",
        "```\nNo screenshots: nothing on screen changed.\n```",
        "Text\n\n    No screenshots: nothing on screen changed.",
        "    No screenshots: nothing on screen changed.",
        "![version](https://img.shields.io/github/v/release/o/r)",
        "![version](https://badgen.net/npm/v/x.png)",
        "Write `![after](https://example.com/after.png)` there.",
        "<img alt=\"no source\">",
    ] {
        assert!(!shows_or_explains(lacking), "{lacking}");
    }
}

/// A pull request as `gh pr view` gives it, changing `files` of `count` in all.
fn pr(number: u64, body: &str, files: &[&str], count: u64) -> Value {
    let files: Vec<Value> = files.iter().map(|path| json!({"path": path})).collect();
    json!({"number": number, "headRefOid": "abc", "body": body, "files": files, "changedFiles": count})
}

#[test]
fn only_a_pull_request_with_interface_files_needs_them() {
    let cwd = Path::new("/nowhere");
    assert!(pr_lacks_screenshots(cwd, &pr(1, "Text", &["src/lib.rs", "src/App.tsx"], 2)));
    assert!(!pr_lacks_screenshots(cwd, &pr(1, PICTURE, &["src/App.tsx"], 1)));
    assert!(!pr_lacks_screenshots(cwd, &pr(1, FAILED, &["src/App.tsx"], 1)));
    assert!(!pr_lacks_screenshots(cwd, &pr(1, "Text", &["src/lib.rs"], 1)));
}

#[test]
fn the_files_github_left_out_of_the_list_are_read_too() {
    let lists = |path: &str| format!(r#"echo '{{"filename": "{path}", "status": "modified"}}'"#);
    let repo = gh_repo("screenshots-left-out", &lists("src/App.tsx"));
    assert!(pr_lacks_screenshots(&repo, &pr(71, "Text", &["src/lib.rs"], 101)));
    std::fs::write(repo.join(".git/gh-ref"), lists("src/more.rs")).unwrap();
    // The whole list of a head commit is read once a day.
    assert!(pr_lacks_screenshots(&repo, &pr(71, "Text", &["src/lib.rs"], 101)));
    assert!(!pr_lacks_screenshots(&repo, &pr(72, "Text", &["src/lib.rs"], 101)));
    // A list that cannot be read may hide an interface file.
    std::fs::write(repo.join(".git/gh-ref"), "exit 1").unwrap();
    assert!(pr_lacks_screenshots(&repo, &pr(73, "Text", &["src/lib.rs"], 101)));
}
