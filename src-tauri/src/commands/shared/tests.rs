use super::*;
use crate::access::Peer;
use crate::db::shared::Device;

fn will() -> Peer {
    Peer {
        device: Device {
            id: "nMac".into(),
            login: "will@x.com".into(),
            name: "wills-mbp".into(),
            os: "macOS".into(),
        },
        name: "Will".into(),
    }
}

#[test]
fn the_owner_has_full_access_under_their_own_name() {
    let w = whoami_for(None, false, Some(will()));
    assert_eq!(
        w,
        Whoami {
            access: Access::Full,
            login: "owner".into(),
            name: "Will".into(),
            owner: "Will".into(),
            mac: "wills-mbp".into()
        }
    );
}

#[test]
fn a_caller_reads_the_owners_harness() {
    let daniel = Caller {
        login: "daniel@x.com".into(),
        name: "Daniel".into(),
    };
    let w = whoami_for(Some(daniel.clone()), false, Some(will()));
    assert_eq!(
        w,
        Whoami {
            access: Access::Read,
            login: "daniel@x.com".into(),
            name: "Daniel".into(),
            owner: "Will".into(),
            mac: "wills-mbp".into()
        }
    );
    assert_eq!(
        whoami_for(Some(daniel), true, Some(will())).access,
        Access::Guest
    );
}

#[test]
fn without_tailscale_the_owner_is_unnamed() {
    assert_eq!(
        whoami_for(None, false, None),
        Whoami {
            access: Access::Full,
            login: "owner".into(),
            name: String::new(),
            owner: String::new(),
            mac: String::new()
        }
    );
}

fn status() -> Value {
    serde_json::json!({
        "Self": { "UserID": 1 },
        "User": {
            "1": { "LoginName": "will@x.com", "DisplayName": "Will" },
            "25034679555830268": { "LoginName": "daniel@x.com", "DisplayName": "Daniel" },
            "3": { "LoginName": "priya@x.com", "DisplayName": "" },
            "4": { "LoginName": "tagged-devices", "DisplayName": "Tagged Devices" }
        },
        "Peer": {
            "a": { "UserID": 25034679555830268u64, "HostName": "daniels-old", "Online": false, "LastSeen": "2026-12-01T10:00:00Z" },
            "b": { "UserID": 25034679555830268u64, "HostName": "daniels-mbp", "Online": false, "LastSeen": "2026-12-03T10:00:00Z" },
            "c": { "UserID": 3, "HostName": "priyas-mbp", "Online": true, "LastSeen": "0001-01-01T00:00:00Z" },
            "d": { "UserID": 3, "HostName": "priyas-ipad", "Online": false, "LastSeen": "2026-12-03T10:00:00Z" },
            "e": { "UserID": 4, "Online": true, "Tags": ["tag:server"] },
            "f": { "UserID": 1, "Online": true },
            "g": { "UserID": 99, "Online": true },
            "h": { "UserID": 3, "Online": true, "Tags": ["tag:ci"] }
        }
    })
}

fn invite(login: &str, name: &str) -> shared::Invite {
    shared::Invite {
        login: login.into(),
        name: name.into(),
        added_at: "2026-12-14 10:00:00".into(),
    }
}

#[test]
fn people_are_everyone_signed_in_but_the_owner() {
    let list = people(&status(), &[]);
    assert_eq!(
        list,
        [
            Person {
                login: "daniel@x.com".into(),
                name: "Daniel".into(),
                device: "daniels-mbp".into(),
                online: false,
                last_seen: Some("2026-12-03T10:00:00Z".into()),
                invited: false
            },
            Person {
                login: "priya@x.com".into(),
                name: "priya@x.com".into(),
                device: "priyas-mbp".into(),
                online: true,
                last_seen: None,
                invited: false
            },
        ]
    );
}

#[test]
fn invited_people_are_marked_and_kept_when_gone_from_the_tailnet() {
    let list = people(
        &status(),
        &[invite("daniel@x.com", "Dan"), invite("ann@x.com", "Ann")],
    );
    let names: Vec<_> = list.iter().map(|p| (p.name.as_str(), p.invited)).collect();
    assert_eq!(
        names,
        [("Ann", true), ("Daniel", true), ("priya@x.com", false)]
    );
}

#[test]
fn no_status_is_no_people() {
    assert_eq!(people(&Value::Null, &[]), []);
}

fn daniel() -> Caller {
    Caller {
        login: "daniel@x.com".into(),
        name: "Daniel".into(),
    }
}

#[test]
fn a_chat_line_carries_the_callers_name_or_the_owners() {
    assert_eq!(author_for(Some(daniel()), Some(will())), daniel());
    assert_eq!(
        author_for(None, Some(will())),
        Caller {
            login: "owner".into(),
            name: "Will".into()
        }
    );
    assert_eq!(author_for(None, None).name, "Owner");
    let unnamed = Peer {
        name: String::new(),
        ..will()
    };
    assert_eq!(owner_name(Some(unnamed)), "Owner");
}

#[test]
fn a_message_is_trimmed_and_neither_empty_nor_too_long() {
    assert_eq!(message_text("  hi \n").unwrap(), "hi");
    assert!(message_text(" \n ")
        .unwrap_err()
        .contains("Write a message"));
    assert!(message_text(&"x".repeat(crate::tools::MAX_TEXT + 1))
        .unwrap_err()
        .contains("too long"));
}

#[test]
fn a_line_sent_to_claude_says_who_wrote_it_and_who_sent_it() {
    let c = crate::db::open(":memory:").unwrap();
    let chat = shared::new_chat(&c, "Chat", false, &[]).unwrap().id;
    let m = shared::post(
        &c,
        chat,
        shared::CLAUDE,
        "Claude",
        "It merged at 10:48.",
        "claude",
    )
    .unwrap();
    assert_eq!(
        forwarded(&m, "Will"),
        "It merged at 10:48.\n\n— Claude · sent by Will"
    );
}

#[test]
fn the_chat_list_says_whether_sharing_is_on() {
    let c = crate::db::open(":memory:").unwrap();
    let chat = shared::new_chat(&c, "Chat", false, &[]).unwrap().id;
    let list = chat_list(&c).unwrap();
    assert!(list.sharing);
    assert_eq!(
        list.chats.iter().map(|ch| ch.id).collect::<Vec<_>>(),
        [chat]
    );
    crate::db::set_setting(&c, crate::remote::SHARING, "false").unwrap();
    assert!(!chat_list(&c).unwrap().sharing);
}

#[test]
fn a_chat_holds_its_messages_and_invites_only() {
    let c = crate::db::open(":memory:").unwrap();
    let p = crate::db::create_project(&c, "Harness").unwrap().id;
    let a = start_chat(&c, "A", false, &[p.clone()]).unwrap().id;
    let b = start_chat(&c, "B", false, &[p]).unwrap().id;
    shared::post(&c, a, "owner", "Will", "in a", "message").unwrap();
    invite_all(
        &c,
        b,
        &[Invitee {
            login: " daniel@x.com ".into(),
            name: " Daniel ".into(),
        }],
    )
    .unwrap();
    let (ca, cb) = (chat_in(&c, a).unwrap(), chat_in(&c, b).unwrap());
    assert_eq!((ca.messages.len(), ca.invites.len()), (1, 0));
    assert_eq!(
        (
            cb.messages.len(),
            cb.invites[0].login.as_str(),
            cb.invites[0].name.as_str()
        ),
        (0, "daniel@x.com", "Daniel")
    );
    assert!(chat_in(&c, 99).unwrap_err().contains("No chat 99"));
}

#[test]
fn a_blank_title_is_named_for_the_chat() {
    let c = crate::db::open(":memory:").unwrap();
    let chat = start_chat(&c, "  ", false, &[]).unwrap();
    assert_eq!(chat.title, format!("Chat {}", chat.id));
    assert_eq!(
        start_chat(&c, " Release ", false, &[]).unwrap().title,
        "Release"
    );
}

#[test]
fn a_blank_title_is_named_for_the_first_project() {
    let c = crate::db::open(":memory:").unwrap();
    let a = crate::db::create_project(&c, "harness").unwrap().id;
    let b = crate::db::create_project(&c, "other").unwrap().id;
    assert_eq!(
        start_chat(&c, "", false, &[a.clone(), b]).unwrap().title,
        "harn… 💬"
    );
    assert_eq!(start_chat(&c, "Mine", false, &[a]).unwrap().title, "Mine");
    assert_eq!(start_chat(&c, "", true, &[]).unwrap().title, "All 💬");
}

#[test]
fn short_and_multi_byte_names_are_cut_safely() {
    let c = crate::db::open(":memory:").unwrap();
    let title = |name: &str| {
        let p = crate::db::create_project(&c, name).unwrap().id;
        context_title(&c, false, &[p]).unwrap().unwrap()
    };
    assert_eq!(title("abcde"), "abcde 💬");
    assert_eq!(title("abcdef"), "abcd… 💬");
    assert_eq!(title("héllo wörld"), "héll… 💬");
    assert_eq!(title("日本語日本語"), "日本語日… 💬");
    assert_eq!(context_title(&c, false, &[]).unwrap(), None);
    assert_eq!(context_title(&c, false, &["nope".into()]).unwrap(), None);
}

#[test]
fn a_blank_chat_is_renamed_when_it_gets_its_first_context() {
    let c = crate::db::open(":memory:").unwrap();
    let a = crate::db::create_project(&c, "harness").unwrap().id;
    let b = crate::db::create_project(&c, "other").unwrap().id;
    let chat = start_chat(&c, "", false, &[]).unwrap();
    assert_eq!(
        change_context(&c, chat.id, false, &[]).unwrap().title,
        format!("Chat {}", chat.id)
    );
    assert_eq!(
        change_context(&c, chat.id, false, &[a.clone()])
            .unwrap()
            .title,
        "harn… 💬"
    );
    assert_eq!(
        change_context(&c, chat.id, false, &[b]).unwrap().title,
        "harn… 💬"
    );
    let all = start_chat(&c, "", false, &[]).unwrap();
    assert_eq!(
        change_context(&c, all.id, true, &[]).unwrap().title,
        "All 💬"
    );
}

#[test]
fn a_chat_the_user_renamed_keeps_its_name_when_it_gets_a_context() {
    let c = crate::db::open(":memory:").unwrap();
    let a = crate::db::create_project(&c, "harness").unwrap().id;
    let chat = start_chat(&c, "Release", false, &[]).unwrap();
    assert_eq!(
        change_context(&c, chat.id, false, &[a]).unwrap().title,
        "Release"
    );
}

#[test]
fn a_chat_is_about_known_projects_only() {
    let c = crate::db::open(":memory:").unwrap();
    let p = crate::db::create_project(&c, "Harness").unwrap().id;
    assert_eq!(known_projects(&c, &[p.clone()]).unwrap(), [p.clone()]);
    assert_eq!(
        known_projects(&c, &["nope".into()]).unwrap_err(),
        "No project with id nope."
    );
    assert!(start_chat(&c, "A", false, &[p, "nope".into()]).is_err());
}

#[test]
fn nobody_is_invited_to_a_chat_about_no_project() {
    let c = crate::db::open(":memory:").unwrap();
    let chat = start_chat(&c, "A", false, &[]).unwrap().id;
    let daniel = Invitee {
        login: "daniel@x.com".into(),
        name: "Daniel".into(),
    };
    assert_eq!(
        invite_all(&c, chat, std::slice::from_ref(&daniel)).unwrap_err(),
        "Add a project to the chat before inviting anyone."
    );
    assert!(invite_all(&c, 99, &[daniel])
        .unwrap_err()
        .contains("No chat 99"));
}

#[test]
fn an_all_chat_takes_invites_with_no_stored_project() {
    let c = crate::db::open(":memory:").unwrap();
    let chat = start_chat(&c, "Everything", true, &[]).unwrap();
    assert!(chat.all && chat.projects.is_empty());
    invite_all(
        &c,
        chat.id,
        &[Invitee {
            login: "daniel@x.com".into(),
            name: "Daniel".into(),
        }],
    )
    .unwrap();
    assert_eq!(shared::invites(&c, chat.id).unwrap().len(), 1);
    let a = crate::db::create_project(&c, "A").unwrap().id;
    let changed = change_context(&c, chat.id, false, std::slice::from_ref(&a)).unwrap();
    assert_eq!((changed.all, changed.projects), (false, vec![a]));
    assert!(change_context(&c, chat.id, true, &[]).unwrap().all);
}

#[test]
fn a_context_is_changed_only_for_an_open_chat_and_known_projects() {
    let c = crate::db::open(":memory:").unwrap();
    let a = crate::db::create_project(&c, "A").unwrap().id;
    let b = crate::db::create_project(&c, "B").unwrap().id;
    let chat = start_chat(&c, "Chat", false, &[a.clone()]).unwrap().id;
    assert_eq!(
        change_context(&c, chat, false, &[b.clone()])
            .unwrap()
            .projects,
        [b.clone()]
    );
    assert!(change_context(&c, chat, false, &["nope".into()]).is_err());
    assert_eq!(shared::chat_projects(&c, chat).unwrap(), [b.clone()]);
    assert!(change_context(&c, 99, false, &[a])
        .unwrap_err()
        .contains("No chat 99"));
}

#[test]
fn a_vote_closes_once_everyone_in_the_chat_has_voted() {
    let c = crate::db::open(":memory:").unwrap();
    let chat = start_chat(&c, "Release", false, &[]).unwrap().id;
    shared::invite(&c, chat, "daniel@x.com", "Daniel").unwrap();
    let q = shared::post(&c, chat, shared::OWNER, "Will", "Ship it?", "message").unwrap();
    let opened = shared::start_vote(
        &c,
        chat,
        q.id,
        &["Yes".into(), "No".into()],
        5,
        shared::OWNER,
        "Will",
        "Will",
    )
    .unwrap();
    let will = author_for(None, Some(will()));
    vote(&c, &will, chat, opened.id, "Yes").unwrap();
    assert_eq!(chat_in(&c, chat).unwrap().votes.len(), 1);
    vote(&c, &daniel(), chat, opened.id, "No").unwrap();
    let state = chat_in(&c, chat).unwrap();
    assert!(state.votes.is_empty());
    assert_eq!(state.messages.last().unwrap().kind, "vote");
    assert!(vote(&c, &daniel(), chat, opened.id, "No")
        .unwrap_err()
        .contains("ended"));
}

#[test]
fn the_chat_closes_votes_whose_time_is_up() {
    let c = crate::db::open(":memory:").unwrap();
    let chat = start_chat(&c, "Release", false, &[]).unwrap().id;
    let q = shared::post(&c, chat, shared::OWNER, "Will", "Ship it?", "message").unwrap();
    shared::start_vote(
        &c,
        chat,
        q.id,
        &["Yes".into(), "No".into()],
        5,
        shared::OWNER,
        "Will",
        "Will",
    )
    .unwrap();
    c.execute(
        "UPDATE chat_votes SET ends_at = '2000-01-01T00:00:00.000Z'",
        [],
    )
    .unwrap();
    let state = chat_in(&c, chat).unwrap();
    assert!(state.votes.is_empty());
    assert_eq!(
        state.messages.last().unwrap().vote.as_ref().unwrap().missed,
        ["Will"]
    );
}
