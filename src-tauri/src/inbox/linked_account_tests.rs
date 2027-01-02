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
fn a_teams_chat_belongs_to_teams_not_to_gmail() {
    assert!(matches!(account_of(&conversation_in("teams")), LinkedAccount::Teams));
    assert!(matches!(account_of(&conversation_in("gmail")), LinkedAccount::Gmail));
    assert_eq!(LinkedAccount::Teams.name(), "Microsoft Teams");
    let sent = LinkedAccount::Teams.send_file(&conversation_in("teams"), Path::new("/made-up/3f2a"), "lease.pdf");
    assert_eq!(sent, Err("Harness sends files only in Google Messages chats, not in Microsoft Teams.".into()));
}
