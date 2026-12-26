//! A conversation's rules.

use super::*;

#[test]
fn conversation_rules_add_the_tools_then_the_cleanup_section_after_the_base_rules() {
    let base = crate::prompts::fill(crate::prompts::text(include_str!("../../../../prompts/conversation.md")), &[("exe", &crate::prompts::exe()), ("id", "42")]);
    let tools = crate::prompts::fill(crate::prompts::text(include_str!("../../../../prompts/conversation-harness.md")), &[("project", "p1")]);
    let cleanup = crate::prompts::text(include_str!("../../../../prompts/conversation-cleanup.md"));
    assert!(base.contains("`harness-command queue add <file>`"), "{base}");
    assert_eq!(conversation_rules(42, false, false, "p1"), base);
    assert_eq!(conversation_rules(42, false, true, "p1"), format!("{base}\n\n{tools}"));
    assert_eq!(conversation_rules(42, true, false, "p1"), format!("{base}\n\n{cleanup}"));
    assert_eq!(conversation_rules(42, true, true, "p1"), format!("{base}\n\n{tools}\n\n{cleanup}"));
    assert!(conversation_rules(42, false, true, "p2").contains("has the id p2;"));
}

#[test]
fn conversation_rules_give_the_message_command_with_the_conversations_number() {
    let rules = conversation_rules(42, false, false, "p1");
    assert!(rules.contains("`harness-command message 42 \"<text>\"`"), "{rules}");
    assert!(rules.contains(&format!("<string>{}</string>", crate::prompts::exe())), "{rules}");
    assert!(rules.contains("<key>StartCalendarInterval</key>"), "{rules}");
    assert!(!rules.contains("{{"), "{rules}");
}

#[test]
fn a_conversation_starts_with_the_users_text_then_its_images() {
    let talk = QueueItem { text: " hello \n".into(), ..item(1, "p", "talking") };
    assert_eq!(conversation_prompt(&talk), "hello");
    let with_images = QueueItem { images: vec!["/a.png".into(), "/b.png".into()], ..talk };
    assert_eq!(conversation_prompt(&with_images), "hello\n\nImages that come with it; Read each one:\n- /a.png\n- /b.png\n");
}
