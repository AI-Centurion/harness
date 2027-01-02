use crate::commands::media_file_name;

#[test]
fn a_media_file_is_named_by_a_hash_not_the_senders_id() {
    let name = media_file_name("111@s.whatsapp.net", "../../evil");
    assert_eq!(name.len(), 64);
    assert!(name.chars().all(|c| c.is_ascii_hexdigit()));
    assert_ne!(name, media_file_name("111@s.whatsapp.net", "other"));
}

mod with_a_client {
    use whatsapp_rust::waproto::prelude::MessageField;
    use whatsapp_rust::waproto::whatsapp as wa;

    use super::super::support::{helper, offline_client};
    use crate::commands::{answer, downloadable_part, mark_read, media_file_name, parse_jid};
    use crate::protocol::{Command, MessageToMarkRead};

    #[test]
    fn an_address_must_be_whatsapps() {
        assert_eq!(parse_jid("111@s.whatsapp.net").unwrap().to_string(), "111@s.whatsapp.net");
        assert!(parse_jid("bad").unwrap_err().starts_with("not a WhatsApp address: bad: "));
    }

    #[test]
    fn the_part_to_download_is_whichever_file_the_message_has() {
        let mut m = wa::Message::default();
        assert!(downloadable_part(&m).is_none());
        let mut document = wa::message::DocumentMessage::default();
        document.file_length = Some(4);
        m.document_message = MessageField::some(document);
        assert_eq!(downloadable_part(&m).unwrap().file_length(), Some(4));
        for (set, length) in [
            (Box::new(|m: &mut wa::Message, n| m.sticker_message = MessageField::some({ let mut s = wa::message::StickerMessage::default(); s.file_length = Some(n); s })) as Box<dyn Fn(&mut wa::Message, u64)>, 5),
            (Box::new(|m: &mut wa::Message, n| m.audio_message = MessageField::some({ let mut a = wa::message::AudioMessage::default(); a.file_length = Some(n); a })), 6),
            (Box::new(|m: &mut wa::Message, n| m.video_message = MessageField::some({ let mut v = wa::message::VideoMessage::default(); v.file_length = Some(n); v })), 7),
            (Box::new(|m: &mut wa::Message, n| m.image_message = MessageField::some({ let mut i = wa::message::ImageMessage::default(); i.file_length = Some(n); i })), 8),
        ] {
            set(&mut m, length);
            assert_eq!(downloadable_part(&m).unwrap().file_length(), Some(length));
        }
    }

    fn read(messages: Vec<(&str, String)>) -> Command {
        let messages = messages.into_iter().map(|(id, service_data)| MessageToMarkRead { id: id.into(), service_data }).collect();
        Command { kind: "read".into(), messages, ..Command::default() }
    }

    #[tokio::test]
    async fn marking_read_needs_readable_messages_and_a_connection() {
        let (helper, _) = helper("mark-read");
        let client = offline_client(&helper.folder).await;
        assert_eq!(mark_read(&client, &read(vec![])).await, Ok(()));
        assert!(mark_read(&client, &read(vec![("1", "nope".into())])).await.unwrap_err().starts_with("unreadable service data"));
        let bad_chat = r#"{"chat":"bad","sender":"111@s.whatsapp.net"}"#.to_string();
        assert!(mark_read(&client, &read(vec![("1", bad_chat)])).await.unwrap_err().starts_with("not a WhatsApp address: bad"));
        let bad_sender = r#"{"chat":"111@s.whatsapp.net","sender":"bad"}"#.to_string();
        assert!(mark_read(&client, &read(vec![("1", bad_sender)])).await.unwrap_err().starts_with("not a WhatsApp address: bad"));
        let group = r#"{"chat":"120363@g.us","sender":"111@s.whatsapp.net"}"#.to_string();
        let person = r#"{"chat":"111@s.whatsapp.net","sender":"111@s.whatsapp.net"}"#.to_string();
        assert!(mark_read(&client, &read(vec![("1", group)])).await.is_err());
        assert!(mark_read(&client, &read(vec![("2", person)])).await.is_err());
    }

    /// What the helper answers to `command` while it is not connected.
    async fn answered(test: &str, command: Command) -> serde_json::Value {
        let (helper, written) = helper(test);
        let client = offline_client(&helper.folder).await;
        std::fs::write(helper.folder.join("media").join(media_file_name("111@s.whatsapp.net", "fetched")), "photo").unwrap();
        answer(&helper, &client, command).await;
        written.events().remove(0)
    }

    fn command(kind: &str, message_id: &str, service_data: &str) -> Command {
        Command { request: 3, kind: kind.into(), conversation: "111@s.whatsapp.net".into(), text: "hi".into(), message_id: message_id.into(), service_data: service_data.into(), ..Command::default() }
    }

    #[tokio::test]
    async fn every_command_is_answered_with_its_number_and_what_went_wrong() {
        let unknown = answered("answer-unknown", command("dance", "", "")).await;
        assert_eq!(unknown, serde_json::json!({ "type": "answer", "request": 3, "error": "unknown command \"dance\"" }));
        let read = answered("answer-read", command("read", "", "")).await;
        assert_eq!(read, serde_json::json!({ "type": "answer", "request": 3 }));
        let sent = answered("answer-send", command("send", "", "")).await;
        assert!(sent["request"] == 3 && !sent["error"].as_str().unwrap().is_empty(), "{sent}");
    }

    #[tokio::test]
    async fn a_file_fetched_before_is_given_again_and_a_text_has_none() {
        let fetched = answered("answer-fetched", command("download", "fetched", "")).await;
        assert!(fetched["file"].as_str().unwrap().ends_with(&media_file_name("111@s.whatsapp.net", "fetched")), "{fetched}");
        let text = answered("answer-text", command("download", "text", r#"{"chat":"111@s.whatsapp.net","sender":"111@s.whatsapp.net"}"#)).await;
        assert_eq!(text["error"], "This message has no file.");
        let unreadable = answered("answer-unreadable", command("download", "new", "nope")).await;
        assert!(unreadable["error"].as_str().unwrap().starts_with("unreadable service data"), "{unreadable}");
    }
}
