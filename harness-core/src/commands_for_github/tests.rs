use super::workflow_times::{step_times, Job, JobStep, StepTime};
use super::*;
use crate::folder_sizes::FolderSize;
use crate::git;

fn run(
    command: &str,
    seconds: f64,
    processor_seconds: Option<f64>,
    written_bytes: Option<u64>,
) -> RecordedRun {
    RecordedRun {
        repository: "o/app".into(),
        command: command.into(),
        seconds,
        processor_seconds,
        written_bytes,
    }
}

fn found(
    runs: Vec<RecordedRun>,
    folders: Vec<FolderSize>,
    steps: &[(&'static str, StepTime)],
) -> Vec<CommandToMove> {
    let on_github = RepositoryOnGithub {
        runner_cores: 4,
        step_times: steps.iter().copied().collect(),
    };
    commands_to_move(&CommandRecords { runs, folders }, &|_| {
        Some(on_github.clone())
    })
    .commands
}

fn step(seconds: f64, wait_and_setup: f64) -> StepTime {
    StepTime {
        seconds,
        wait_and_setup,
    }
}

#[test]
fn a_command_is_known_by_its_one_heavy_part() {
    let kind = |text| command_kind(text).map(|k| k.name);
    assert_eq!(
        kind("cd /a && export X=1; RUST_LOG=a timeout 600 cargo test -q 2>&1 | tail -5"),
        Some("cargo test")
    );
    assert_eq!(kind("(npx vitest run a.test.ts)"), Some("npm test"));
    assert_eq!(kind("npm run test:unit"), Some("npm test"));
    for none in [
        "cargo testing",
        "echo 'cargo test'",
        "cargo test; cargo clippy",
        "sleep 60; npm test",
        "harness-command check",
        "npm test; harness-command check --rust",
        "cat > a <<E\nnpm test\nE",
    ] {
        assert_eq!(kind(none), None, "{none}");
    }
}

#[test]
fn one_heavy_run_is_enough_even_when_github_is_slower() {
    let light = run("cargo test a", 6.0, Some(8.0), Some(1));
    assert!(found(vec![light.clone()], vec![], &[]).is_empty());
    let commands = found(
        vec![
            light,
            run("cargo test", 100.0, Some(360.0), Some(3_000_000_000)),
        ],
        vec![],
        &[],
    );
    assert_eq!(commands.len(), 1);
    assert_eq!(
        (commands[0].runs, commands[0].longest_command.as_str()),
        (2, "cargo test")
    );
    // 360 s of processor time, twice that on a runner, over 3.6 cores, after the assumed 75 s.
    assert_eq!(
        commands[0].github,
        Some(GithubTime {
            seconds: 275.0,
            runners: 1,
            measured: false
        })
    );
    assert_eq!(
        commands[0].reasons,
        [
            "wrote at least 3.0 GB in one run",
            "used 6 minutes of processor time in one run"
        ]
    );
}

#[test]
fn a_workflows_measured_time_is_used_and_split_only_while_that_saves_ten_seconds() {
    let steps = [
        ("npm test", step(100.0, 20.0)),
        ("cargo test", step(60.0, 40.0)),
    ];
    let commands = found(
        vec![
            run("npm test", 200.0, None, None),
            run("cargo test", 150.0, None, None),
        ],
        vec![],
        &steps,
    );
    // 20 + 100 / 8 with 8 runners: going from 4 to 8 saves 12.5 s.
    assert_eq!(
        commands[0].github,
        Some(GithubTime {
            seconds: 32.5,
            runners: 8,
            measured: true
        })
    );
    assert_eq!(
        commands[1].github,
        Some(GithubTime {
            seconds: 100.0,
            runners: 1,
            measured: true
        })
    );
    assert_eq!(
        commands[1].reasons,
        ["would finish 50 seconds sooner on GitHub"]
    );
}

#[test]
fn a_build_folder_counts_for_its_repositorys_cargo_commands() {
    let folder = |repository: &str| FolderSize {
        folder: "/c/cargo-target".into(),
        repository: Some(repository.into()),
        bytes: 2_000_000_000,
    };
    let runs = vec![
        run("cargo build", 9.0, None, None),
        run("go test", 9.0, None, None),
    ];
    assert!(found(runs.clone(), vec![folder("o/other")], &[]).is_empty());
    let commands = found(runs, vec![folder("o/app")], &[]);
    assert_eq!(
        commands.iter().map(|c| c.name).collect::<Vec<_>>(),
        ["cargo build"]
    );
    assert_eq!(
        commands[0].reasons,
        ["its build folder keeps 2.0 GB on this Mac"]
    );
}

#[test]
fn a_repository_github_does_not_show_is_named_not_judged() {
    let records = CommandRecords {
        runs: vec![run("cargo test", 900.0, Some(900.0), None)],
        folders: vec![],
    };
    let evaluation = commands_to_move(&records, &|_| None);
    assert_eq!(
        report(&evaluation, 1, 1),
        "No command of the last day should move to GitHub (1 recorded).\n\nNot judged, as `gh` could not read the repository on GitHub: o/app"
    );
}

#[test]
fn step_times_are_the_median_of_the_linux_jobs() {
    let job = |label: &str, seconds: f64| Job {
        labels: vec![label.into()],
        wait: 5.0,
        seconds: seconds + 30.0,
        steps: vec![
            JobStep {
                name: "Run npm ci".into(),
                seconds: 9.0,
            },
            JobStep {
                name: "Run cargo test --workspace".into(),
                seconds,
            },
        ],
    };
    let times = step_times(vec![
        vec![job("ubuntu-latest", 50.0)],
        vec![job("ubuntu-latest", 60.0), job("macos-26", 500.0)],
        vec![job("ubuntu-latest", 90.0)],
    ]);
    assert_eq!(
        times.into_iter().collect::<Vec<_>>(),
        [("cargo test", step(60.0, 35.0))]
    );
}

#[test]
fn a_repositorys_commands_are_proposed_once_in_one_item() {
    let conn = db::open(":memory:").unwrap();
    let checkout = std::env::temp_dir().join(format!("harness-propose-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&checkout);
    std::fs::create_dir_all(&checkout).unwrap();
    for args in [
        &["init", "-q"][..],
        &["remote", "add", "origin", "https://github.com/o/app.git"],
    ] {
        git::run("git", &checkout, args).unwrap();
    }
    let commands = found(
        vec![
            run("cargo test", 100.0, Some(360.0), None),
            run("go test", 90.0, Some(400.0), None),
        ],
        vec![],
        &[],
    );
    assert!(propose(&conn, &commands).unwrap().is_empty());
    let project = db::create_project(&conn, "App").unwrap();
    db::add_project_context(&conn, &project.id, &checkout.to_string_lossy()).unwrap();
    let items = propose(&conn, &commands).unwrap();
    assert!(propose(&conn, &commands).unwrap().is_empty());
    assert_eq!(items.len(), 1);
    let item = db::queue_item(&conn, items[0]).unwrap();
    assert_eq!(
        (item.state.as_str(), item.text.lines().next()),
        (
            "proposed",
            Some("Run o/app's go test, cargo test on GitHub instead of this Mac")
        )
    );
    std::fs::remove_dir_all(&checkout).unwrap();
}

#[test]
fn the_report_gives_each_commands_figures() {
    assert_eq!(
        report(&Evaluation::default(), 3, 1),
        "No command of the last day should move to GitHub (3 recorded)."
    );
    let runs = vec![
        run("cargo  test\n-q", 150.0, None, None),
        run("cargo test", 8.0, None, None),
        run("cargo test", 7.0, None, None),
    ];
    let commands = found(runs, vec![], &[("cargo test", step(60.0, 40.0))]);
    assert_eq!(
        report(&Evaluation { commands, ..Default::default() }, 3, 7),
        "Commands of the last 7 days to move to GitHub (3 recorded):\n\no/app: cargo test\n\
         - Why: would finish 50 seconds sooner on GitHub\n\
         - Longest of 3 runs (median 8 seconds): 150 seconds here, about 100 on GitHub with 1 runner, from its workflow runs\n\
         - That run: `cargo test -q`"
    );
}
