use serde_json::json;

use super::*;

#[test]
fn an_agent_on_a_run_is_alive_until_it_is_stopped_and_resumes_what_reached_this_mac() {
    let data = data();
    let session = data.join("away-session.jsonl");
    std::fs::write(&session, "earlier\n").unwrap();
    let run = RemoteRun { id: "run-of-a-remote-agent".into(), transcript: session, launch: json!({}), ..Default::default() };
    let login = Login::main();

    let handle = start_remote("away", &login, run, Some("Go.")).unwrap();

    assert!(alive(&handle));
    let started = remote_run(&handle).unwrap();
    assert_eq!((started.transcript_start, started.launch["resume"].as_bool()), (8, Some(true)));
    assert!(remote_agents().iter().any(|(h, _, run)| *h == handle && !run.ended));

    stop(&handle).unwrap();
    assert!(!alive(&handle));
    assert!(remote_run(&handle).unwrap().ended);
}

#[test]
fn a_run_saved_by_an_earlier_version_with_a_field_since_removed_is_still_read() {
    data();
    let run = RemoteRun { id: "run-of-an-earlier-version".into(), launch: json!({}), ..Default::default() };
    let handle = start_remote("saved-earlier", &Login::main(), run.clone(), None).unwrap();
    let file = dir(&handle).unwrap().join("remote-run.json");
    let mut saved: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    saved["code_quality"] = true.into();
    std::fs::write(&file, saved.to_string()).unwrap();

    assert_eq!(remote_run(&handle).unwrap().id, run.id);
    stop(&handle).unwrap();
}

#[test]
fn another_run_takes_over_only_from_the_one_the_agent_is_on() {
    data();
    let login = Login::main();
    let handle = start_remote("swapped", &login, RemoteRun { id: "first".into(), ..Default::default() }, Some("Go.")).unwrap();
    let inbox = std::fs::read(dir(&handle).unwrap().join("inbox.jsonl")).unwrap();
    let second = RemoteRun { id: "second".into(), ..remote_run(&handle).unwrap() };
    assert_eq!(replace_remote_run(&handle, "first", &second), Ok(true));
    assert_eq!(remote_run(&handle).unwrap().id, "second");
    assert_eq!(std::fs::read(dir(&handle).unwrap().join("inbox.jsonl")).unwrap(), inbox);
    assert_eq!(replace_remote_run(&handle, "first", &RemoteRun::default()), Ok(false));
    end_remote_run(&handle);
    assert_eq!(replace_remote_run(&handle, "second", &RemoteRun::default()), Ok(false));
}
