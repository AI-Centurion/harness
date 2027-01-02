use whatsapp_rust::waproto::prelude::MessageField;
use whatsapp_rust::waproto::whatsapp as wa;
use whatsapp_rust::Jid;

use crate::incoming::Incoming;

fn older(from_me: bool, participant: Option<&str>) -> wa::WebMessageInfo {
    let mut key = wa::MessageKey::default();
    key.id = Some("M1".into());
    key.from_me = Some(from_me);
    key.participant = participant.map(String::from);
    let mut text = wa::Message::default();
    text.conversation = Some("hi".into());
    let mut web = wa::WebMessageInfo::default();
    web.key = MessageField::some(key);
    web.message = MessageField::some(text);
    web.message_timestamp = Some(1_700_000_000);
    web
}

#[test]
fn an_older_message_is_from_the_chat_me_or_the_group_member() {
    let (chat, own, group) = (Jid::pn("111"), Jid::pn("999"), Jid::group("120363"));
    let theirs = older(false, None);
    let mine = older(true, None);
    let members = older(false, Some("222@s.whatsapp.net"));
    assert_eq!(Incoming::older(&chat, Some(&own), &theirs).unwrap().sender, chat);
    assert_eq!(Incoming::older(&chat, Some(&own), &mine).unwrap().sender, own);
    let in_group = Incoming::older(&group, Some(&own), &members).unwrap();
    assert_eq!((in_group.sender, in_group.sent_at, in_group.id.as_str()), (Jid::pn("222"), 1_700_000_000, "M1"));
}

#[test]
fn an_older_message_with_no_sender_to_name_is_left_out() {
    let (group, own) = (Jid::group("120363"), Jid::pn("999"));
    assert!(Incoming::older(&group, Some(&own), &older(false, None)).is_none());
    assert!(Incoming::older(&Jid::pn("111"), None, &older(true, None)).is_none());
}

#[test]
fn an_older_message_that_does_not_say_is_theirs_and_without_a_time_is_from_1970() {
    let chat = Jid::pn("111");
    let mut web = older(true, None);
    let mut key = web.key.as_option().unwrap().clone();
    key.from_me = None;
    web.key = MessageField::some(key);
    web.message_timestamp = None;
    let m = Incoming::older(&chat, Some(&Jid::pn("999")), &web).unwrap();
    assert_eq!((m.from_me, m.sender, m.sent_at), (false, chat, 0));
}
