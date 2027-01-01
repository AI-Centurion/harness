use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

use super::*;

mod affected;
mod turn;

const CHECK_YML: &str = include_str!("../../../.github/workflows/check.yml");

fn strings(a: &[&str]) -> Vec<String> {
    a.iter().map(|s| s.to_string()).collect()
}

#[test]
fn the_repositorys_workflow_gives_its_checks_and_the_build_each_with_its_job() {
    assert_eq!(
        steps_from_workflow(CHECK_YML),
        [
            Step::new("typecheck", "npx tsc --noEmit"),
            Step::new("typecheck", "npm run lint"),
            Step::new("ui-tests", "npm test"),
            Step::new("rust", "npm run build"),
            Step::new("rust", "cargo clippy --workspace --all-targets -- -D warnings"),
            Step::new("rust", "cargo test --workspace"),
        ]
    );
}

#[test]
fn runs_outside_jobs_multi_line_runs_and_comments_are_no_steps() {
    let text = "on:\n  - run: echo not a job\njobs:\n  a:\n    steps:\n      # - run: commented\n      - run: |\n          echo many\n      - run: cargo fmt --check\n";
    assert_eq!(steps_from_workflow(text), [Step::new("a", "cargo fmt --check")]);
}

#[test]
fn a_step_split_across_machines_by_its_environment_is_run_whole() {
    let text = "jobs:\n  a:\n    steps:\n      - run: npm test -- $SHARD\n      - run: cargo test -- --ignored\n";
    assert_eq!(steps_from_workflow(text), [Step::new("a", "npm test"), Step::new("a", "cargo test -- --ignored")]);
}

#[test]
fn an_unknown_flag_is_a_usage_error() {
    for args in [&["--bogus"][..], &["--all", "--bogus"]] {
        assert_eq!(run_cli(&strings(args)), 1, "{args:?}");
    }
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("harness-check-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn age(path: &Path, by: Duration) {
    std::fs::File::open(path).unwrap().set_modified(SystemTime::now() - by).unwrap();
}

#[test]
fn npm_ci_is_needed_when_node_modules_is_missing_or_older_than_the_lockfile() {
    let dir = temp_dir("npm-ci");
    assert!(!needs_npm_ci(&dir), "no lockfile");
    std::fs::write(dir.join("package-lock.json"), "{}").unwrap();
    assert!(needs_npm_ci(&dir), "no node_modules");
    std::fs::create_dir(dir.join("node_modules")).unwrap();
    age(&dir.join("package-lock.json"), Duration::from_secs(60));
    assert!(!needs_npm_ci(&dir), "node_modules newer");
    age(&dir.join("node_modules"), Duration::from_secs(120));
    assert!(needs_npm_ci(&dir), "node_modules older");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_plan_builds_dist_only_when_missing_installs_only_when_out_of_date_and_adds_no_second_clippy() {
    let dir = temp_dir("plan");
    let steps = strings(&["npx tsc --noEmit", "npm run lint", "npm test", "cargo clippy --workspace --all-targets -- -D warnings", "cargo test --workspace"]);
    let commands = || {
        let plan = plan(CHECK_YML, &dir);
        (plan.setup, plan.steps.into_iter().map(|s| s.command).collect::<Vec<_>>())
    };
    assert_eq!(commands(), (vec![BUILD], steps.clone()));
    std::fs::write(dir.join("Cargo.toml"), "").unwrap();
    std::fs::write(dir.join("package-lock.json"), "{}").unwrap();
    std::fs::create_dir(dir.join("dist")).unwrap();
    assert_eq!(commands(), (vec![NPM_CI], steps));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_workflow_without_clippy_gets_clippy_only_with_a_cargo_toml() {
    let dir = temp_dir("plan-no-clippy");
    let text = CHECK_YML.replace("      - run: cargo clippy --workspace --all-targets -- -D warnings\n", "");
    let added_clippy = || plan(&text, &dir).steps.contains(&Step::new("clippy", CLIPPY));
    assert!(!added_clippy());
    std::fs::write(dir.join("Cargo.toml"), "").unwrap();
    assert!(added_clippy());
    std::fs::remove_file(dir.join("Cargo.toml")).unwrap();
    std::fs::create_dir(dir.join("Cargo.toml")).unwrap();
    assert!(!added_clippy(), "a folder named Cargo.toml is no manifest");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn only_the_steps_a_github_workflow_accepts_are_left_to_github() {
    let commands = |steps: &[Step]| steps.iter().map(|s| s.command.clone()).collect::<Vec<_>>();
    let mut steps = vec![Step::new("typecheck", "npm test"), Step::new("rust", "cargo test --workspace"), Step::new("clippy", CLIPPY)];
    let dir = temp_dir("no-workflows");
    assert!(take_steps_for_github(&mut steps, &dir).is_empty());
    assert_eq!(steps.len(), 3);
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    assert_eq!(take_steps_for_github(&mut steps, root), ["npm test", "cargo test --workspace"]);
    assert_eq!(commands(&steps), [CLIPPY]);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn tsc_errors_are_kept_and_its_noise_dropped() {
    let output = "\n> tsc\nsrc/a.ts(3,7): error TS2322: Type 'string' is not assignable to type 'number'.\n";
    assert_eq!(error_lines(output), "src/a.ts(3,7): error TS2322: Type 'string' is not assignable to type 'number'.");
}

#[test]
fn a_cargo_error_keeps_the_lines_that_say_where_it_is() {
    let output = "   Compiling harness-core v0.1.0\nerror[E0308]: mismatched types\n --> src/check.rs:10:5\n  |\n10 |     1\n   |     ^ expected `bool`\n\nFor more information about this error, try `rustc --explain E0308`.\nerror: could not compile `harness-core`\n";
    assert_eq!(
        error_lines(output),
        "error[E0308]: mismatched types\n --> src/check.rs:10:5\n  |\n10 |     1\n…\nerror: could not compile `harness-core`"
    );
}

#[test]
fn a_failed_cargo_test_keeps_its_name_and_panic_but_not_the_tests_that_passed() {
    let output = "running 3 tests\ntest a_usage_error_gives_the_usage ... ok\ntest b ... FAILED\ntest c ... ok\ntest d ... ok\n\nfailures:\n\n---- b stdout ----\nthread 'b' panicked at src/lib.rs:5:9:\nassertion `left == right` failed\n  left: 1\n right: 2\n";
    let lines = error_lines(output);
    assert!(lines.contains("test b ... FAILED"), "{lines}");
    assert!(lines.contains("panicked at src/lib.rs:5:9") && lines.contains(" right: 2"), "{lines}");
    assert!(!lines.contains("a_usage_error") && !lines.contains("test c") && !lines.contains("running 3 tests"), "{lines}");
}

#[test]
fn vitest_failures_are_kept() {
    let output = " RUN  v3.0.0\n ✓ src/ok.test.ts (3 tests) 5ms\n ❯ src/bad.test.ts (1 test | 1 failed)\n   × adds 2ms\n\n FAIL  src/bad.test.ts > adds\nAssertionError: expected 3 to be 4\n ❯ src/bad.test.ts:4:20\n\n Test Files  1 failed | 1 passed (2)\n";
    let lines = error_lines(output);
    assert!(lines.contains("× adds") && lines.contains("AssertionError: expected 3 to be 4"), "{lines}");
    assert!(!lines.contains("src/ok.test.ts"), "{lines}");
}

#[test]
fn output_without_an_error_line_gives_its_last_lines() {
    let output: String = (1..=100).map(|i| format!("line {i}\n")).collect();
    let lines = error_lines(&output);
    assert_eq!(lines.lines().count(), 40);
    assert!(lines.starts_with("line 61\n") && lines.ends_with("line 100"));
}

#[test]
fn steps_run_at_once_and_each_gives_its_output_and_result() {
    let steps = [Step::new("a", "sleep 1; echo one"), Step::new("b", "sleep 1; echo two >&2; exit 3")];
    let start = Instant::now();
    let mut outcomes = Vec::new();
    let records = StepRecords { files: temp_dir("step-records"), waited: Duration::from_secs(2) };
    run_parallel(&steps, &std::env::var("PATH").unwrap(), &records, |o| outcomes.push((o.command.clone(), o.passed, o.output.clone())));
    assert!(start.elapsed() < Duration::from_millis(1900), "{:?}", start.elapsed());
    outcomes.sort();
    assert_eq!(outcomes.iter().map(|(_, passed, output)| (*passed, output.as_str())).collect::<Vec<_>>(), [(true, "one\n"), (false, "two\n")]);
    let names = std::fs::read_dir(&records.files).unwrap().map(|f| f.unwrap().file_name().into_string().unwrap());
    let (starts, ends): (Vec<_>, Vec<_>) = names.partition(|n| n.ends_with(".start.json"));
    assert_eq!((starts.len(), ends.len()), (2, 2), "{starts:?} {ends:?}");
}

#[test]
fn a_plan_fails_when_a_command_fails_and_runs_no_step_after_a_failed_setup() {
    let dir = temp_dir("run-plan");
    let records = StepRecords { files: dir.join("records"), waited: Duration::ZERO };
    let step_ran = dir.join("step-ran");
    let exit_code = |setup: &'static str, step: &str| {
        let _ = std::fs::remove_file(&step_ran);
        let steps = vec![Step::new("a", &format!("touch '{}'; {step}", step_ran.display()))];
        run_plan(&Plan { setup: vec![setup], steps }, &child_path(), &records)
    };
    assert_eq!((exit_code("true", "true"), step_ran.exists()), (0, true));
    assert_eq!((exit_code("true", "false"), step_ran.exists()), (1, true));
    assert_eq!((exit_code("false", "true"), step_ran.exists()), (1, false));
    std::fs::remove_dir_all(&dir).unwrap();
}
