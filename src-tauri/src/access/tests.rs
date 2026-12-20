use super::*;
use crate::db;

fn memory_db() -> Connection {
    db::open(":memory:").unwrap()
}

/// The hash is the code itself here: what matters is that the same one is used to keep and to take a code.
fn admit_with(c: &Connection, key: &str, pair: Option<&str>, invite: Option<&str>, name: &str) -> Admitted {
    let hello = Hello { pair: pair.map(Into::into), invite: invite.map(Into::into), key: None, name: name.into() };
    admit(c, key, &hello, |code| code.to_string()).unwrap()
}

fn admit_by_link(c: &Connection, key: &str, link: &str) -> Decision {
    let hello = Hello { key: Some(link.into()), ..Hello::default() };
    admit(c, key, &hello, |code| code.to_string()).unwrap().decision
}

#[test]
fn a_build_link_lets_in_every_browser_that_brings_its_key_with_full_access() {
    let c = memory_db();
    assert_eq!(admit_by_link(&c, "phone", "secret"), Decision::Refuse, "no build link was made here");
    db::set_setting(&c, LINK_KEY, "secret").unwrap();
    assert_eq!(admit_by_link(&c, "phone", "secret"), Decision::Grant(Access::Full));
    assert_eq!(admit_by_link(&c, "mac", "secret"), Decision::Grant(Access::Full));
    assert_eq!(admit_with(&c, "phone", None, None, "").decision, Decision::Grant(Access::Full), "later tunnels need no key");
    assert_eq!(admit_by_link(&c, "stranger", "guess"), Decision::Refuse);
}

#[test]
fn a_device_gets_the_access_it_was_given_or_none() {
    assert_eq!(decide(Some("full"), false), Decision::Grant(Access::Full));
    assert_eq!(decide(Some("read"), true), Decision::Grant(Access::Read));
    assert_eq!(decide(Some("asking"), false), Decision::Ask);
    assert_eq!(decide(Some("refused"), true), Decision::Refuse);
    assert_eq!(decide(None, true), Decision::Grant(Access::Guest));
    assert_eq!(decide(None, false), Decision::Refuse);
}

#[test]
fn a_pairing_code_pairs_one_device_with_its_access() {
    let c = memory_db();
    shared::add_pairing_code(&c, "code", "full").unwrap();
    let a = admit_with(&c, "phone", Some("code"), None, " Will's phone ");
    assert_eq!(a, Admitted { decision: Decision::Grant(Access::Full), peer: Peer { key: "phone".into(), name: "Will's phone".into() }, asked: false });
    // Later tunnels need no code.
    assert_eq!(admit_with(&c, "phone", None, None, "").decision, Decision::Grant(Access::Full));
}

#[test]
fn a_used_pairing_code_asks_the_owner_once() {
    let c = memory_db();
    shared::add_pairing_code(&c, "code", "read").unwrap();
    admit_with(&c, "first", Some("code"), None, "");
    let a = admit_with(&c, "second", Some("code"), None, "");
    assert_eq!((a.decision, a.asked, a.peer.name.as_str()), (Decision::Ask, true, "Phone"));
    assert!(!admit_with(&c, "second", Some("code"), None, "").asked);
    // A paired device that brings an old code keeps its access.
    assert_eq!(admit_with(&c, "first", Some("code"), None, "").decision, Decision::Grant(Access::Read));
}

#[test]
fn an_invite_link_makes_a_guest_under_the_name_they_typed() {
    let c = memory_db();
    let project = db::create_project(&c, "A").unwrap().id;
    let chat = shared::new_chat(&c, "About A", false, &[project]).unwrap().id;
    shared::add_invite_link(&c, chat, "link").unwrap();
    let a = admit_with(&c, "guest", None, Some("link"), "Daniel");
    assert_eq!((a.decision, a.peer.name.as_str()), (Decision::Grant(Access::Guest), "Daniel"));
    assert_eq!(admit_with(&c, "guest", None, None, "someone else").peer.name, "Daniel");
    // The link works once.
    assert_eq!(admit_with(&c, "other", None, Some("link"), "Ann").decision, Decision::Refuse);
}

#[test]
fn a_stranger_is_refused() {
    let c = memory_db();
    assert_eq!(admit_with(&c, "stranger", None, None, "").decision, Decision::Refuse);
    assert_eq!(admit_with(&c, "stranger", None, Some("made up"), "").decision, Decision::Refuse);
}

#[test]
fn verdicts_follow_the_label_and_access() {
    use Verdict::*;
    let refused = |v: Verdict| matches!(v, Refuse(_));
    for access in [Access::Read, Access::Full] {
        assert_eq!(verdict("list_queue", access), Run);
        assert_eq!(verdict("whoami", access), Run);
        assert!(refused(verdict("open_url", access)));
        assert!(refused(verdict("no_such_command", access)));
    }
    assert_eq!(verdict("add_queue_item", Access::Full), Run);
    assert_eq!(verdict("get_settings", Access::Full), Run);
    assert_eq!(verdict("save_seen", Access::Full), Run);
    assert!(refused(verdict("add_queue_item", Access::Read)));
    assert!(refused(verdict("get_settings", Access::Read)));
    assert_eq!(verdict("save_seen", Access::Read), Skip);
    for cmd in ["post_chat", "list_chats", "chat_messages", "start_vote", "cast_vote"] {
        assert_eq!(verdict(cmd, Access::Read), Run, "{cmd}");
        assert_eq!(verdict(cmd, Access::Full), Run, "{cmd}");
    }
    assert!(refused(verdict("deliver_to_claude", Access::Read)));
    assert!(refused(verdict("send_chat_to_claude", Access::Read)));
    for cmd in ["new_chat", "set_chat_context", "rename_chat", "create_invite_link"] {
        assert!(refused(verdict(cmd, Access::Read)), "{cmd}");
        assert!(refused(verdict(cmd, Access::Guest)), "{cmd}");
        assert_eq!(verdict(cmd, Access::Full), Run, "{cmd}");
    }
    assert!(refused(verdict("end_chat", Access::Read)));
    assert_eq!(verdict("end_chat", Access::Full), Run);
    for access in [Access::Read, Access::Guest, Access::Full] {
        assert_eq!(verdict("save_attachment", access), Run, "a guest adds images to chat messages");
        assert_eq!(verdict("read_attachment", access), Run, "a guest sees images in chat messages");
    }
    assert!(refused(verdict("save_attachment", Access::None)));
    assert!(refused(verdict("post_chat", Access::None)));
    assert!(refused(verdict("list_queue", Access::None)));
}

#[test]
fn every_label_is_given_once() {
    let mut names: Vec<_> = LABELS.iter().map(|(n, _)| *n).collect();
    names.sort_unstable();
    let before = names.len();
    names.dedup();
    assert_eq!(names.len(), before);
}

#[test]
fn a_guest_runs_only_what_has_a_guest_rule() {
    use Verdict::*;
    let refused = |v: Verdict| matches!(v, Refuse(_));
    for cmd in ["list_queue", "chat_messages", "post_chat", "whoami", "pull_requests"] {
        assert_eq!(verdict(cmd, Access::Guest), Run, "{cmd}");
    }
    // Read commands that name folders or files anywhere, and every Own, Write and Private command.
    for cmd in ["folder_repos", "browse_files", "checkout_folder", "read_file", "tmux_sessions", "save_seen", "add_queue_item", "get_settings", "new_chat", "create_invite_link", "end_chat"] {
        assert!(refused(verdict(cmd, Access::Guest)), "{cmd}");
    }
    assert!(refused(verdict("open_url", Access::Guest)));
}
