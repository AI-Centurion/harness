use super::*;

const OWNER: &str = "will@example.com";

fn peer(login: &str, id: &str) -> Peer {
    Peer {
        device: Device {
            id: id.into(),
            login: login.into(),
            name: "phone".into(),
            os: "iOS".into(),
        },
        name: "Someone".into(),
    }
}

fn tailnet(token: bool, p: Option<&Peer>, known: Known) -> Decision {
    decide(Listener::Tailnet, token, p, Some(OWNER), known)
}

#[test]
fn loopback_goes_by_the_token_alone() {
    let daniel = peer("daniel@example.com", "n1");
    let invited = Known {
        invited: true,
        ..Known::default()
    };
    assert_eq!(
        decide(
            Listener::Loopback,
            true,
            None,
            Some(OWNER),
            Known::default()
        ),
        Decision::Grant(Access::Full)
    );
    assert_eq!(
        decide(
            Listener::Loopback,
            false,
            None,
            Some(OWNER),
            Known::default()
        ),
        Decision::Refuse
    );
    // An identity on loopback came from a header anyone on the Mac can send: it counts for nothing.
    assert_eq!(
        decide(
            Listener::Loopback,
            false,
            Some(&daniel),
            Some(OWNER),
            invited
        ),
        Decision::Refuse
    );
}

#[test]
fn a_tailnet_request_with_no_identity_is_refused() {
    assert_eq!(
        tailnet(
            true,
            None,
            Known {
                pinned: true,
                ..Known::default()
            }
        ),
        Decision::Refuse
    );
    assert_eq!(
        tailnet(
            true,
            Some(&peer(OWNER, "")),
            Known {
                pinned: true,
                ..Known::default()
            }
        ),
        Decision::Refuse
    );
}

#[test]
fn full_access_on_the_tailnet_needs_the_token_and_a_paired_device() {
    let mine = peer(OWNER, "n1");
    let pinned = Known {
        pinned: true,
        ..Known::default()
    };
    assert_eq!(
        tailnet(true, Some(&mine), pinned),
        Decision::Grant(Access::Full)
    );
    assert_eq!(tailnet(true, Some(&mine), Known::default()), Decision::Pair);
    // A paired device without the token is only one of the owner's devices.
    assert_eq!(tailnet(false, Some(&mine), pinned), Decision::Ask);
    // Someone else holding a copied token on an unpaired device gets nothing from it.
    assert_eq!(
        tailnet(true, Some(&peer("eve@example.com", "n9")), Known::default()),
        Decision::Refuse
    );
}

#[test]
fn invited_people_are_guests_and_everyone_else_is_refused() {
    let daniel = peer("daniel@example.com", "n2");
    assert_eq!(
        tailnet(
            false,
            Some(&daniel),
            Known {
                invited: true,
                ..Known::default()
            }
        ),
        Decision::Grant(Access::Guest)
    );
    assert_eq!(
        tailnet(
            true,
            Some(&daniel),
            Known {
                invited: true,
                ..Known::default()
            }
        ),
        Decision::Grant(Access::Guest)
    );
    assert_eq!(
        tailnet(false, Some(&daniel), Known::default()),
        Decision::Refuse
    );
    // An answer about a device counts only for the owner's own devices.
    assert_eq!(
        tailnet(
            false,
            Some(&daniel),
            Known {
                answer: Some("read"),
                ..Known::default()
            }
        ),
        Decision::Refuse
    );
}

#[test]
fn the_owner_on_a_new_device_is_asked_about_until_answered() {
    let mine = peer(OWNER, "n3");
    let answered = |a| Known {
        answer: Some(a),
        ..Known::default()
    };
    assert_eq!(tailnet(false, Some(&mine), Known::default()), Decision::Ask);
    assert_eq!(
        tailnet(false, Some(&mine), answered("asking")),
        Decision::Ask
    );
    assert_eq!(
        tailnet(false, Some(&mine), answered("read")),
        Decision::Grant(Access::Read)
    );
    assert_eq!(
        tailnet(false, Some(&mine), answered("refused")),
        Decision::Refuse
    );
}

#[test]
fn with_no_owner_known_nobody_is_the_owner() {
    let mine = peer(OWNER, "n3");
    assert_eq!(
        decide(Listener::Tailnet, true, Some(&mine), None, Known::default()),
        Decision::Refuse
    );
    assert_eq!(
        decide(
            Listener::Tailnet,
            false,
            Some(&peer("", "n3")),
            Some(""),
            Known::default()
        ),
        Decision::Refuse
    );
}

#[test]
fn decide_with_reads_the_database() {
    let c = crate::db::open(":memory:").unwrap();
    let daniel = peer("daniel@example.com", "n2");
    let mine = peer(OWNER, "n1");
    let go =
        |p: &Peer, token| decide_with(&c, Listener::Tailnet, token, Some(p), Some(OWNER)).unwrap();
    assert_eq!(go(&daniel, false), Decision::Refuse);
    let chat = shared::new_chat(&c, "Chat", false, &[]).unwrap().id;
    shared::invite(&c, chat, "daniel@example.com", "Daniel").unwrap();
    assert_eq!(go(&daniel, false), Decision::Grant(Access::Guest));

    assert_eq!(go(&mine, true), Decision::Pair);
    shared::pin_device(&c, &mine.device).unwrap();
    assert_eq!(go(&mine, true), Decision::Grant(Access::Full));

    let other = peer(OWNER, "n4");
    shared::ask_access(&c, &other.device, "100.64.0.4").unwrap();
    shared::set_device_access(&c, "n4", "read").unwrap();
    assert_eq!(go(&other, false), Decision::Grant(Access::Read));

    // Loopback never looks anything up.
    assert_eq!(
        decide_with(&c, Listener::Loopback, false, Some(&daniel), Some(OWNER)).unwrap(),
        Decision::Refuse
    );
}

#[test]
fn whois_names_the_person_and_device() {
    let json = r#"{"Node":{"StableID":"nAbc","Name":"pixel.tail1.ts.net.","ComputedName":"pixel","Hostinfo":{"OS":"android","Hostname":"Pixel-8"}},
        "UserProfile":{"LoginName":"daniel@example.com","DisplayName":"Daniel Lee"}}"#;
    let p = parse_whois(json).unwrap();
    assert_eq!(
        p.device,
        Device {
            id: "nAbc".into(),
            login: "daniel@example.com".into(),
            name: "pixel".into(),
            os: "android".into()
        }
    );
    assert_eq!(p.name, "Daniel Lee");
}

#[test]
fn whois_falls_back_for_missing_names() {
    let host = r#"{"Node":{"StableID":"n1","Hostinfo":{"Hostname":"Pixel-8"}},"UserProfile":{"LoginName":"d@x.com"}}"#;
    let p = parse_whois(host).unwrap();
    assert_eq!(
        (
            p.device.name.as_str(),
            p.device.os.as_str(),
            p.name.as_str()
        ),
        ("Pixel-8", "", "d@x.com")
    );
    let dns = r#"{"Node":{"StableID":"n1","Name":"pixel.tail1.ts.net."},"UserProfile":{"LoginName":"d@x.com","DisplayName":""}}"#;
    let p = parse_whois(dns).unwrap();
    assert_eq!(
        (p.device.name.as_str(), p.name.as_str()),
        ("pixel", "d@x.com")
    );
    let bare = r#"{"Node":{"StableID":"n1"},"UserProfile":{"LoginName":"d@x.com"}}"#;
    assert_eq!(parse_whois(bare).unwrap().device.name, "");
}

#[test]
fn whois_without_a_person_or_device_is_nobody() {
    assert_eq!(parse_whois("not json"), None);
    assert_eq!(
        parse_whois(r#"{"Node":{"StableID":"n1"},"UserProfile":{"LoginName":"tagged-devices"}}"#),
        None
    );
    assert_eq!(
        parse_whois(r#"{"Node":{"StableID":"n1"},"UserProfile":{"LoginName":""}}"#),
        None
    );
    assert_eq!(
        parse_whois(r#"{"Node":{"StableID":""},"UserProfile":{"LoginName":"d@x.com"}}"#),
        None
    );
    assert_eq!(
        parse_whois(r#"{"UserProfile":{"LoginName":"d@x.com"}}"#),
        None
    );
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
    for cmd in [
        "post_chat",
        "list_chats",
        "chat_messages",
        "start_vote",
        "cast_vote",
    ] {
        assert_eq!(verdict(cmd, Access::Read), Run, "{cmd}");
        assert_eq!(verdict(cmd, Access::Full), Run, "{cmd}");
    }
    assert!(refused(verdict("deliver_to_claude", Access::Read)));
    assert!(refused(verdict("send_chat_to_claude", Access::Read)));
    for cmd in [
        "new_chat",
        "set_chat_context",
        "rename_chat",
        "invite_people",
    ] {
        assert!(refused(verdict(cmd, Access::Read)), "{cmd}");
        assert!(refused(verdict(cmd, Access::Guest)), "{cmd}");
        assert_eq!(verdict(cmd, Access::Full), Run, "{cmd}");
    }
    assert!(refused(verdict("end_chat", Access::Read)));
    assert_eq!(verdict("end_chat", Access::Full), Run);
    for access in [Access::Read, Access::Guest, Access::Full] {
        assert_eq!(
            verdict("save_attachment", access),
            Run,
            "a guest adds images to chat messages"
        );
        assert_eq!(
            verdict("read_attachment", access),
            Run,
            "a guest sees images in chat messages"
        );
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
    for cmd in [
        "list_queue",
        "chat_messages",
        "post_chat",
        "whoami",
        "pull_requests",
    ] {
        assert_eq!(verdict(cmd, Access::Guest), Run, "{cmd}");
    }
    // Read commands that name folders or files anywhere, and every Own, Write and Private command.
    for cmd in [
        "folder_repos",
        "browse_files",
        "checkout_folder",
        "read_file",
        "tmux_sessions",
        "save_seen",
        "add_queue_item",
        "get_settings",
        "new_chat",
        "invite_people",
        "end_chat",
    ] {
        assert!(refused(verdict(cmd, Access::Guest)), "{cmd}");
    }
    assert!(refused(verdict("open_url", Access::Guest)));
}
