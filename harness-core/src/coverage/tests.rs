//! `harness-command coverage`'s script in a repository without a coverage tool, with a bare repository as GitHub and a
//! stand-in for `gh` that keeps the pull request's description in a file.

use std::os::unix::fs::PermissionsExt;

use super::*;

const GH: &str = r#"#!/bin/sh
case "$*" in
  "pr view --json number,baseRefName,headRefOid")
    [ -f "$BODY" ] || { echo "no pull requests found for branch" >&2; exit 1; }
    printf '{"number":7,"baseRefName":"main","headRefOid":"%s"}' "$(git rev-parse HEAD)" ;;
  "pr view 7 --json body") node -e 'process.stdout.write(JSON.stringify({ body: require("fs").readFileSync(process.argv[1], "utf8") }))' "$BODY" ;;
  "pr edit 7 --body-file "*) cp "$5" "$BODY" ;;
  *) echo "unexpected gh $*" >&2; exit 1 ;;
esac
"#;

/// A repository for test `name` whose branch changed a file, pushed to a bare repository, with the stand-in `gh`.
struct Stage {
    root: PathBuf,
    path: String,
}

impl Stage {
    fn new(name: &str) -> Stage {
        let root = std::env::temp_dir().join(format!("harness-coverage-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("bin")).unwrap();
        std::fs::write(root.join("bin/gh"), GH).unwrap();
        std::fs::set_permissions(root.join("bin/gh"), std::fs::Permissions::from_mode(0o755)).unwrap();
        let path = format!("{}:{}", root.join("bin").display(), std::env::var("PATH").unwrap());
        let stage = Stage { root, path };
        stage.git(&["init", "-q", "--bare", "github.git"]);
        stage.git(&["init", "-q", "-b", "main", "work"]);
        std::fs::write(stage.work().join("a.ts"), "export const a = 1;\n").unwrap();
        for args in [&["add", "."][..], &["-c", "user.name=T", "-c", "user.email=t@t", "commit", "-qm", "one"], &["remote", "add", "origin", "../github.git"], &["push", "-q", "origin", "main"], &["switch", "-qc", "feature"]] {
            stage.git_in_work(args);
        }
        std::fs::write(stage.work().join("a.ts"), "export const a = 2;\n").unwrap();
        stage.git_in_work(&["-c", "user.name=T", "-c", "user.email=t@t", "commit", "-qam", "two"]);
        stage
    }

    fn work(&self) -> PathBuf {
        self.root.join("work")
    }

    fn git(&self, args: &[&str]) {
        let out = Command::new("git").args(args).current_dir(&self.root).output().unwrap();
        assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    }

    fn git_in_work(&self, args: &[&str]) {
        let out = Command::new("git").args(args).current_dir(self.work()).output().unwrap();
        assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    }

    fn coverage(&self, args: &[&str]) -> Result<String, String> {
        let body = self.root.join("body.md");
        let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
        if args.is_empty() {
            return coverage_from(&self.work(), &[("PATH", &self.path), ("BODY", &body.to_string_lossy())]);
        }
        ScriptFolder::write().unwrap().run(&self.work(), &args, &[("PATH", &self.path), ("BODY", &body.to_string_lossy())])
    }

    fn body(&self) -> String {
        std::fs::read_to_string(self.root.join("body.md")).unwrap()
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

#[test]
fn coverage_takes_no_arguments() {
    assert_eq!(coverage_cli(&["--all".to_string()]).unwrap_err(), crate::usage("coverage"));
}

#[test]
fn a_branch_without_a_pull_request_is_told_to_open_one() {
    let stage = Stage::new("no-pull-request");
    let error = stage.coverage(&["commands"]).unwrap_err();
    assert!(error.starts_with("This branch has no pull request"), "{error}");
}

#[test]
fn without_a_coverage_tool_the_section_says_why_and_a_second_run_replaces_it() {
    let stage = Stage::new("no-tool");
    let description = "What changed.\n\n## Question for Ada\n\nWhich one?\n";
    std::fs::write(stage.root.join("body.md"), description).unwrap();
    let plan: Value = serde_json::from_str(&stage.coverage(&["commands"]).unwrap()).unwrap();
    assert_eq!(plan["pullRequest"], 7);
    assert_eq!(plan["commands"], serde_json::json!([]));
    let answer = stage.coverage(&[]).unwrap();
    assert!(answer.ends_with("Written into the description of pull request #7."), "{answer}");
    let section = "## Coverage\n\nCoverage was not measured: the project has no coverage command: CLAUDE.md names none, and it has neither a Cargo.toml nor a coverage script in package.json.\n";
    assert_eq!(stage.body(), format!("{description}\n{section}"));
    stage.coverage(&[]).unwrap();
    assert_eq!(stage.body(), format!("{description}\n{section}"));
}

#[test]
fn coverage_outside_a_repository_says_git_found_none() {
    let folder = std::env::temp_dir().join(format!("harness-coverage-no-repository-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    assert_eq!(coverage_from(&folder, &[]), Err("Not a git repository.".to_string()));
    std::fs::remove_dir_all(&folder).unwrap();
}
