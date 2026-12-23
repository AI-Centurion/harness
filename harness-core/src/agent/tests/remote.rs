use serde_json::json;

use super::*;

#[test]
fn an_agent_on_a_run_is_alive_until_it_is_stopped() {
    let data = data();
    let run = RemoteRun {
        id: "run-of-a-remote-agent".into(),
        outbox_start: 0,
        errors_start: 0,
        transcript_start: 0,
        transcript: data.join("session.jsonl"),
        report: data.join("report.md"),
        launch: json!({ "args": [] }),
    };
    std::fs::create_dir_all(data.join("agents/away")).unwrap();
    save_remote_run("json:away", &run).unwrap();

    assert!(alive("json:away"));
    assert_eq!(agent_of_run(&run.id).map(|(handle, _)| handle), Some("json:away".into()));
    assert!(remote_agents().contains(&"json:away".into()));

    stop("json:away").unwrap();
    assert!(!alive("json:away"));
    assert!(agent_of_run(&run.id).is_none());
}
