//! The texts an agent starts with.

use super::*;

#[test]
fn a_personas_prompt_is_read_from_the_agents_file_under_its_name() {
    let data = std::env::temp_dir().join(format!("harness-persona-source-{}", std::process::id()));
    std::fs::create_dir_all(&data).unwrap();
    assert_eq!(persona_source(&data, Some("coder")), None, "no agents file");
    std::fs::write(data.join(crate::commands::settings::AGENTS_FILE), r#"{"coder":{"prompt":"You write code."}}"#).unwrap();
    assert_eq!(persona_source(&data, Some("coder")), Some(SourceText { name: "Persona: coder".into(), text: "You write code.".into() }));
    for none in [Some("other"), Some(""), None] {
        assert_eq!(persona_source(&data, none), None, "{none:?}");
    }
    std::fs::remove_dir_all(&data).unwrap();
}

#[test]
fn a_conversation_runs_as_its_own_persona_and_a_worker_as_its_items() {
    let worker = QueueItem { persona: Some("coder".into()), ..item(1, "p", "working") };
    assert_eq!(item_persona(&worker), Some("coder"));
    let talk = QueueItem { kind: Some("conversation".into()), ..worker };
    assert_eq!(item_persona(&talk), Some(CONVERSATION_PERSONA));
}
