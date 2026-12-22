use super::*;
use crate::check::affected::narrow;

/// The commands of the workflow's UI steps in `dir` after `narrow`.
fn narrowed(dir: &Path) -> Vec<String> {
    let mut steps = plan(CHECK_YML, &[Side::Ui], dir).steps;
    narrow(&mut steps, dir);
    steps.into_iter().map(|s| s.command).collect()
}

#[test]
fn only_vitest_in_a_repository_with_a_known_default_branch_runs_the_affected_tests() {
    let dir = temp_dir("affected");
    let every_test = strings(&["npx tsc --noEmit", "npm run lint", "npm test"]);
    let git = |args: &[&str]| {
        assert!(std::process::Command::new("git")
            .args(args)
            .current_dir(&dir)
            .status()
            .unwrap()
            .success())
    };
    git(&["init", "-q"]);
    std::fs::write(
        dir.join("package.json"),
        r#"{ "scripts": { "test": "vitest run" } }"#,
    )
    .unwrap();
    assert_eq!(narrowed(&dir), every_test, "no origin/HEAD");
    git(&[
        "symbolic-ref",
        "refs/remotes/origin/HEAD",
        "refs/remotes/origin/trunk",
    ]);
    assert_eq!(
        narrowed(&dir),
        strings(&[
            "npx tsc --noEmit",
            "npm run lint",
            "npm test -- --changed 'origin/trunk'"
        ])
    );
    std::fs::write(
        dir.join("package.json"),
        r#"{ "scripts": { "test": "jest" } }"#,
    )
    .unwrap();
    assert_eq!(narrowed(&dir), every_test, "not vitest");
    std::fs::remove_dir_all(&dir).unwrap();
}
