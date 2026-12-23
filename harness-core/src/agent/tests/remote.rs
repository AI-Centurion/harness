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
