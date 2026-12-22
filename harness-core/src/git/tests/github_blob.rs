use super::*;

#[test]
fn github_remote_reads_github_urls_only() {
    for url in [
        "git@github.com:acme/widgets.git",
        "https://github.com/acme/widgets",
        "https://github.com/acme/widgets.git/\n",
        "ssh://git@github.com/acme/widgets",
    ] {
        assert_eq!(github_remote(url), Some(("acme", "widgets")), "{url}");
    }
    for url in [
        "git@gitlab.com:acme/widgets.git",
        "https://github.com/acme",
        "https://github.com/acme/widgets/tree",
        "https://github.com/../x",
        "/tmp/repo",
        "",
    ] {
        assert_eq!(github_remote(url), None, "{url}");
    }
}

#[test]
fn github_blob_url_picks_the_pushed_branch_or_the_default() {
    let dir = repo("github-blob");
    std::fs::create_dir_all(dir.join("docs")).unwrap();
    let file = dir.join("docs/read me#1.md");
    commit(&dir, "docs/read me#1.md", "x\n");
    assert_eq!(github_blob_url(&file), None, "no origin");
    git(
        &dir,
        &["remote", "add", "origin", "git@gitlab.com:acme/widgets.git"],
    );
    git(&dir, &["update-ref", "refs/remotes/origin/main", "main"]);
    git(
        &dir,
        &[
            "symbolic-ref",
            "refs/remotes/origin/HEAD",
            "refs/remotes/origin/main",
        ],
    );
    assert_eq!(github_blob_url(&file), None, "not GitHub");
    git(
        &dir,
        &[
            "remote",
            "set-url",
            "origin",
            "https://github.com/acme/widgets.git",
        ],
    );
    git(&dir, &["checkout", "-qb", "fix/x"]);
    assert_eq!(
        github_blob_url(&file).as_deref(),
        Some("https://github.com/acme/widgets/blob/main/docs/read%20me%231.md")
    );
    git(&dir, &["update-ref", "refs/remotes/origin/fix/x", "HEAD"]);
    git(&dir, &["branch", "-u", "origin/fix/x"]);
    assert_eq!(
        github_blob_url(&file).as_deref(),
        Some("https://github.com/acme/widgets/blob/fix/x/docs/read%20me%231.md")
    );
    assert_eq!(github_blob_url(&dir.join("missing.md")), None);
}
