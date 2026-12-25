use super::*;

/// The commands `records` leave open at `now`.
fn listed_at(records: &[Value], now: &str) -> Vec<BackgroundCommand> {
    tasks_of(records).open_tasks(unix_secs(now).unwrap()).into_iter().map(|t| t.command.clone()).collect()
}

const LATER: &str = "2026-01-01T00:10:00.000Z";

#[test]
fn a_background_command_is_listed_with_its_calls_description_and_command_either_way_it_got_there() {
    let records = [
        bash_call("b1", "npm run dev", true),
        task_started("b1", STARTED, false),
        // Moved to the background on its timeout: the call has no `run_in_background`.
        bash_call("b2", "cargo mutants", false),
        task_started("b2", "2026-01-01T00:05:00.000Z", true),
    ];
    let listed = listed_at(&records, LATER);
    assert_eq!(
        listed,
        [
            BackgroundCommand { task_id: "b1".into(), description: "Run npm run dev".into(), command: Some("npm run dev".into()), started_at: STARTED.into() },
            BackgroundCommand { task_id: "b2".into(), description: "Run cargo mutants".into(), command: Some("cargo mutants".into()), started_at: "2026-01-01T00:05:00.000Z".into() },
        ]
    );
}

#[test]
fn a_background_command_whose_call_is_not_found_is_listed_with_a_fallback_label() {
    let listed = listed_at(&[task_started("b1", STARTED, false)], LATER);
    assert_eq!(listed[0].description, "A command in the background");
    assert_eq!(listed[0].command, None);
    // A call with no description is named by its command.
    let mut call = bash_call("b1", "make", true);
    call["message"]["content"][0]["input"].as_object_mut().unwrap().remove("description");
    assert_eq!(listed_at(&[call, task_started("b1", STARTED, false)], LATER)[0].description, "make");
}

#[test]
fn the_list_has_a_command_exactly_when_the_session_waits_on_one() {
    let started = [bash_call("b1", "sleep 9999", true), task_started("b1", STARTED, false)];
    let ended = [&started[..], &[task_ended("b1")]].concat();
    for (records, now) in [(&started[..], LATER), (&started[..], "2026-01-01T01:59:59.000Z"), (&started[..], "2026-01-01T02:00:00.000Z"), (&ended[..], LATER), (&[][..], LATER)] {
        let tasks = tasks_of(records);
        let now = unix_secs(now).unwrap();
        assert_eq!(!tasks.open_tasks(now).is_empty(), tasks.any_working(now), "{now}");
    }
    assert!(listed_at(&started, "2026-01-01T02:00:00.000Z").is_empty(), "two hours after it started, it is not listed");
}

#[test]
fn a_background_commands_output_is_read_from_the_file_its_transcript_names() {
    let claude = fresh_dir("background-output");
    let dir = claude.join("projects/p");
    let output = claude.join("b1.output");
    let start = iso(unix_now() - 60);
    let mut started = task_started("b1", &start, false);
    started["toolUseResult"]["backgroundOutputPath"] = output.to_str().unwrap().into();
    write_jsonl(&dir.join("s.jsonl"), &[bash_call("b1", "npm run dev", true), started]);
    let listed = read_background_commands(&claude, "s", "s").unwrap();
    // Read through the line filter, the call still names it.
    assert_eq!(listed.iter().map(|c| (c.task_id.as_str(), c.description.as_str())).collect::<Vec<_>>(), [("b1", "Run npm run dev")]);
    assert!(read_background_tasks(&dir.join("s.jsonl")));
    // No output file yet: no output.
    assert_eq!(read_background_output(&claude, "s", "s", "b1").unwrap(), "");
    std::fs::write(&output, "ready on :1420\n").unwrap();
    assert_eq!(read_background_output(&claude, "s", "s", "b1").unwrap(), "ready on :1420\n");
    // A long output gives its end, from a line's start.
    let long: String = (0..20_000).map(|i| format!("line {i}\n")).collect();
    std::fs::write(&output, &long).unwrap();
    let end = read_background_output(&claude, "s", "s", "b1").unwrap();
    assert!(end.len() <= 64 * 1024 && end.starts_with("line ") && end.ends_with("line 19999\n"));
    // Another task, a session with no file yet and a name that is a path.
    assert!(read_background_output(&claude, "s", "s", "b2").is_err());
    assert_eq!(read_background_commands(&claude, "none", "none").unwrap(), []);
    assert!(read_background_commands(&claude, "../s", "s").is_err());
    assert!(read_background_output(&claude, "s", "../../x", "b1").is_err());
    std::fs::remove_dir_all(&claude).unwrap();
}

#[test]
fn only_the_latest_bash_calls_are_kept_to_name_a_task() {
    // A call with no id names nothing.
    let mut unnamed = bash_call("b1", "make", true);
    unnamed["message"]["content"][0].as_object_mut().unwrap().remove("id");
    assert_eq!(listed_at(&[unnamed, task_started("b1", STARTED, false)], LATER)[0].command, None);
    // A call 200 Bash calls back is forgotten; the one just before them is still known.
    let others: Vec<Value> = (0..199).map(|i| bash_call(&format!("x{i}"), "ls", false)).collect();
    let records = [&[bash_call("old", "make old", true), bash_call("kept", "make kept", true)][..], &others, &[task_started("old", STARTED, false), task_started("kept", STARTED, false)]].concat();
    let listed = listed_at(&records, LATER);
    let command = |id: &str| listed.iter().find(|c| c.task_id == id).unwrap().command.clone();
    assert_eq!(command("old"), None);
    assert_eq!(command("kept"), Some("make kept".into()));
    // A start whose time cannot be read is not listed.
    assert!(listed_at(&[task_started("b1", "yesterday", false)], LATER).is_empty());
}
