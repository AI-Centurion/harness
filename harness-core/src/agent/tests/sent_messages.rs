//! Reading back what was sent to an agent, and whether its last turn ended.

use super::*;

/// The folder of agent `json:<name>`, fresh.
fn agent(name: &str) -> PathBuf {
    let agent = data().join("agents").join(name);
    let _ = std::fs::remove_dir_all(&agent);
    std::fs::create_dir_all(&agent).unwrap();
    agent
}

#[test]
fn the_inbox_gives_back_the_messages_and_images_sent() {
    let agent = agent("sent");
    assert_eq!(sent_messages("json:sent").unwrap(), []);
    write_first_inbox(&agent, Some("The brief")).unwrap();
    let image = ImageBlock {
        source: ImageSource {
            source_type: ImageSourceType::Base64,
            media_type: MediaType::Png,
            data: "aGk=".into(),
        },
    };
    let inbox = read_to_string(agent.join("inbox.jsonl"))
        + &line(&user_message("", vec![image])).unwrap()
        + &line(&ClaudeInput::interrupt("i1")).unwrap();
    std::fs::write(agent.join("inbox.jsonl"), inbox).unwrap();
    let message = |text: &str, images: &[&[u8]]| SentMessage {
        text: text.into(),
        images: images.iter().map(|i| i.to_vec()).collect(),
    };
    assert_eq!(
        sent_messages("json:sent").unwrap(),
        [message("The brief", &[]), message("", &[b"hi"])]
    );
    remove_inbox("json:sent").unwrap();
    remove_inbox("json:sent").unwrap();
    assert_eq!(sent_messages("json:sent").unwrap(), []);
}

#[test]
fn a_turn_has_ended_once_its_result_is_the_last_of_the_turn() {
    let agent = agent("ended");
    let ends = |ls: &[&str]| {
        std::fs::write(agent.join("outbox.jsonl"), lines(ls)).unwrap();
        ended("json:ended")
    };
    assert!(ended("json:no-outbox"));
    assert!(ends(&[INIT, ASSISTANT, RESULT]));
    assert!(ends(&[
        INIT,
        ASSISTANT,
        RESULT,
        r#"{"type":"system","subtype":"commands_changed"}"#,
        r#"{"type":"keep_alive"}"#
    ]));
    assert!(!ends(&[INIT, ASSISTANT]));
    assert!(!ends(&[RESULT, INIT]));
    assert!(!ends(&[RESULT, INIT, ASSISTANT, NOTIFICATION]));
    assert!(!ends(&[RESULT, INIT, PERMISSION]));
}
