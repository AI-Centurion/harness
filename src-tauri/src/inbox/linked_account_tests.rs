use std::path::Path;

use super::*;

fn conversation_in(service: &str) -> Conversation {
    Conversation {
        id: 1,
        service: service.into(),
        address: "maria".into(),
        name: "Maria".into(),
        number: None,
        group: false,
        muted: false,
        unread: 0,
        last_text: String::new(),
        last_kind: "text".into(),
        last_from_me: false,
        last_at: 0,
        tab_opened_at: None,
        projects: vec![],
        agent_item: None,
    }
}

// Each account gets a helper of its own that never starts, so no test shares one.
fn account_with_helper_for(service: &'static helper::Service) -> LinkedAccount {
    LinkedAccount::Chats(Box::leak(Box::new(Helper::new(service))))
}

#[test]
fn only_a_google_messages_chat_sends_a_file() {
    let file = Path::new("/made-up/3f2a");
    let google_messages = account_with_helper_for(&google_messages::GOOGLE_MESSAGES);
    let whatsapp = account_with_helper_for(&whatsapp::WHATSAPP);
    let sent = [
        google_messages.send_file(&conversation_in("google_messages"), file, "lease.pdf"),
        whatsapp.send_file(&conversation_in("whatsapp"), file, "lease.pdf"),
        LinkedAccount::Gmail.send_file(&conversation_in("gmail"), file, "lease.pdf"),
    ];
    assert_eq!(
        sent,
        [
            Err("Google Messages is not connected.".into()),
            Err("Harness sends files only in Google Messages chats, not in WhatsApp.".into()),
            Err("Harness sends files only in Google Messages chats, not in Gmail.".into()),
        ]
    );
}

#[test]
fn a_conversation_is_in_the_account_of_its_service() {
    let names = ["whatsapp", "google_messages", "instagram", "gmail", "outlook"].map(|service| account_of(&conversation_in(service)).name());
    assert_eq!(names, ["WhatsApp", "Google Messages", "Instagram", "Gmail", "Outlook"]);
}

#[test]
fn an_email_thread_is_answered_by_replying_to_one_of_its_emails() {
    let sent = [LinkedAccount::Gmail, LinkedAccount::Outlook].map(|account| account.send(&conversation_in("outlook"), "Thanks"));
    assert_eq!(sent, [Err("Reply to one of the conversation's emails.".into()), Err("Reply to one of the conversation's emails.".into())]);
}

#[test]
fn outlook_sends_no_file() {
    let sent = LinkedAccount::Outlook.send_file(&conversation_in("outlook"), Path::new("/made-up/3f2a"), "quote.pdf");
    assert_eq!(sent, Err("Harness sends files only in Google Messages chats, not in Outlook.".into()));
}

#[test]
fn an_emails_attached_file_opens_by_the_ending_of_its_name() {
    let folder = std::env::temp_dir().join(format!("harness-email-file-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&folder).unwrap();
    let downloaded = folder.join("Elm Road kitchen quote.pdf");
    std::fs::write(&downloaded, b"%PDF").unwrap();
    let file = email_file(&downloaded).unwrap();
    std::fs::remove_dir_all(&folder).unwrap();
    assert_eq!((file.path, file.mime.as_str()), (downloaded, "application/octet-stream"));
}
