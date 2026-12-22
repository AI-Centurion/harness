use super::*;

#[test]
fn origin_owner_name_reads_the_remote() {
    let dir = repo("origin-owner-name");
    assert_eq!(origin_owner_name(&dir), None);
    git(
        &dir,
        &["remote", "add", "origin", "git@github.com:Acme/widgets.git"],
    );
    assert_eq!(origin_owner_name(&dir).as_deref(), Some("Acme/widgets"));
    assert!(origin_is(&dir, "acme/WIDGETS"));
    assert_eq!(origin_owner_name(&dir.join("..")), None);
}

#[test]
fn repo_names() {
    assert_eq!(repo_name("acme/widgets"), Ok("widgets"));
    assert_eq!(
        repo_name("https://github.com/acme/widgets.git"),
        Ok("widgets")
    );
    assert_eq!(repo_name("https://github.com/acme/widgets/"), Ok("widgets"));
    assert_eq!(repo_name("git@github.com:acme/widgets.git"), Ok("widgets"));
    assert_eq!(
        repo_name("ssh://git@github.com/acme/widgets"),
        Ok("widgets")
    );
    for bad in [
        "",
        "widgets",
        "-acme/widgets",
        "acme/../x",
        "acme/a b",
        "a/b/c",
        "file:///x",
        "ext::sh",
        "https://x/..",
        "acme/..",
        "../widgets",
    ] {
        assert!(repo_name(bad).is_err(), "{bad}");
    }
}

#[test]
fn repo_names_its_github_repository_and_feature_branch_skips_the_default() {
    let dir = repo("repo-github");
    git(&dir, &["branch", "-M", "main"]);
    assert_eq!(feature_branch(&dir), None);
    git(&dir, &["checkout", "-qb", "fix"]);
    assert_eq!(feature_branch(&dir).as_deref(), Some("fix"));
    let unnamed = serde_json::to_value(crate::git::repo(&dir).unwrap()).unwrap();
    assert_eq!(unnamed["github"], Value::Null);
    git(
        &dir,
        &[
            "remote",
            "add",
            "origin",
            "https://github.com/Acme/Widgets.git",
        ],
    );
    assert_eq!(
        serde_json::to_value(crate::git::repo(&dir).unwrap()).unwrap()["github"],
        "acme/widgets"
    );
}
