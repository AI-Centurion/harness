use grammers_client::tl;

use super::made_up::*;
use crate::names::{address, chat_of, person, Directory};
use crate::protocol::Person;

#[test]
fn an_address_is_the_chats_bot_api_id_both_ways() {
    for (peer, written) in [(to_user(MARIA), "111"), (to_chat(FAMILY), "-222"), (to_channel(TEAM), "-1000000000333")] {
        assert_eq!(address(&peer), written);
        assert_eq!(chat_of(written).unwrap().bot_api_dialog_id_unchecked().to_string(), written);
    }
    assert_eq!(chat_of("maria").unwrap_err(), "not a Telegram chat: maria");
    assert!(chat_of("0").is_err());
}

#[test]
fn a_person_is_named_by_their_name_else_their_username_or_number_until_one_is_known() {
    let named = |user| person(&user);
    assert_eq!(named(maria()), Person { address: "111".into(), name: "Maria".into(), placeholder: false });
    assert_eq!(named(user(5, None, Some("ana"), Some("4420"))).name, "@ana");
    let number = named(user(5, Some(""), None, Some("4420")));
    assert_eq!((number.name.as_str(), number.placeholder), ("+4420", true));
    assert_eq!(named(user(5, None, None, None)).name, "Unknown person");
    assert_eq!(named(tl::enums::User::Empty(tl::types::UserEmpty { id: 5 })).name, "Unknown person");
}

#[test]
fn only_broadcast_channels_count_as_broadcast() {
    let directory = Directory::new(&[], &[basic_group(FAMILY, "Family"), channel(TEAM, "Team", false), channel(NEWS, "News", true)], "999");
    assert!(directory.is_broadcast("-1000000000444"));
    assert!(!directory.is_broadcast("-1000000000333") && !directory.is_broadcast("-222") && !directory.is_broadcast("111"));
    assert_eq!(directory.conversation(&to_channel(TEAM), None).name, "Team");
    assert_eq!(directory.conversation(&to_channel(777), None).name, "");
}
