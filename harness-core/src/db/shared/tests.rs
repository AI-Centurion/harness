use super::*;

fn memory_db() -> Connection {
    crate::db::open(":memory:").unwrap()
}

fn projects(names: &[&str]) -> Vec<String> {
    names.iter().map(|n| n.to_string()).collect()
}

#[test]
fn invites_are_added_renamed_listed_and_removed_per_chat() {
    let c = memory_db();
    let one = new_chat(&c, "One", false, &[]).unwrap().id;
    let two = new_chat(&c, "Two", false, &[]).unwrap().id;
    assert!(!is_invited(&c, "daniel@example.com").unwrap());
    invite(&c, one, "daniel@example.com", "Daniel").unwrap();
    invite(&c, one, "priya@example.com", "Priya").unwrap();
    invite(&c, one, "daniel@example.com", "Daniel K").unwrap();
    invite(&c, two, "daniel@example.com", "Daniel").unwrap();
    assert!(is_invited(&c, "daniel@example.com").unwrap());
    let names: Vec<_> = invites(&c, one)
        .unwrap()
        .into_iter()
        .map(|i| (i.login, i.name))
        .collect();
    assert_eq!(names.len(), 2);
    assert!(names.contains(&("daniel@example.com".into(), "Daniel K".into())));
    remove_invite(&c, one, "daniel@example.com").unwrap();
    assert_eq!(invites(&c, one).unwrap().len(), 1);
    // Still invited to the other chat.
    assert!(is_invited(&c, "daniel@example.com").unwrap());
    remove_invite(&c, two, "daniel@example.com").unwrap();
    assert!(!is_invited(&c, "daniel@example.com").unwrap());
}

#[test]
fn nobody_is_invited_to_a_chat_that_ended_or_never_started() {
    let c = memory_db();
    assert!(invite(&c, 7, "daniel@example.com", "Daniel")
        .unwrap_err()
        .contains("No chat 7"));
    let id = new_chat(&c, "One", false, &[]).unwrap().id;
    end_chat(&c, id).unwrap();
    assert!(invite(&c, id, "daniel@example.com", "Daniel")
        .unwrap_err()
        .contains("ended"));
}

#[test]
fn a_chat_is_started_with_its_context_and_listed_until_it_ends() {
    let c = memory_db();
    let one = new_chat(&c, "Dark mode", false, &projects(&["p1", "p2", "p1"])).unwrap();
    assert_eq!(
        (one.title.as_str(), one.projects.clone()),
        ("Dark mode", projects(&["p1", "p2"]))
    );
    let two = new_chat(&c, "Billing", false, &[]).unwrap();
    assert!(two.id > one.id);
    assert_eq!(chats(&c).unwrap(), [one.clone(), two.clone()]);
    set_chat_context(&c, two.id, false, &projects(&["p3"])).unwrap();
    assert_eq!(chat_projects(&c, two.id).unwrap(), projects(&["p3"]));
    end_chat(&c, one.id).unwrap();
    assert_eq!(
        chats(&c)
            .unwrap()
            .iter()
            .map(|ch| ch.id)
            .collect::<Vec<_>>(),
        [two.id]
    );
    assert!(open_chat(&c, one.id).is_err());
    assert!(chat_projects(&c, one.id).unwrap().is_empty());
    // An ended chat's id is never given again.
    assert!(new_chat(&c, "Three", false, &[]).unwrap().id > two.id);
}

#[test]
fn a_chat_is_renamed_to_its_trimmed_title_while_open() {
    let c = memory_db();
    let id = new_chat(&c, "One", false, &[]).unwrap().id;
    assert_eq!(
        rename_chat(&c, id, "  Dark mode ").unwrap().title,
        "Dark mode"
    );
    assert_eq!(open_chat(&c, id).unwrap().title, "Dark mode");
    assert!(rename_chat(&c, id, " \t ")
        .unwrap_err()
        .contains("needs a name"));
    assert_eq!(open_chat(&c, id).unwrap().title, "Dark mode");
    assert!(rename_chat(&c, 99, "Gone")
        .unwrap_err()
        .contains("No chat 99"));
    end_chat(&c, id).unwrap();
    assert!(rename_chat(&c, id, "Late").unwrap_err().contains("ended"));
}

#[test]
fn a_guest_reaches_only_the_projects_of_their_open_chats() {
    let c = memory_db();
    let one = new_chat(&c, "One", false, &projects(&["p1", "p2"]))
        .unwrap()
        .id;
    let two = new_chat(&c, "Two", false, &projects(&["p2", "p3"]))
        .unwrap()
        .id;
    let other = new_chat(&c, "Other", false, &projects(&["p4"])).unwrap().id;
    invite(&c, one, "dan", "Dan").unwrap();
    invite(&c, two, "dan", "Dan").unwrap();
    invite(&c, other, "priya", "Priya").unwrap();
    assert_eq!(
        chats_for_login(&c, "dan")
            .unwrap()
            .iter()
            .map(|ch| ch.id)
            .collect::<Vec<_>>(),
        [one, two]
    );
    assert_eq!(
        guest_projects(&c, "dan").unwrap(),
        projects(&["p1", "p2", "p3"])
    );
    assert!(is_guest_of(&c, "dan", one).unwrap());
    assert!(!is_guest_of(&c, "dan", other).unwrap());
    assert!(guest_may_reach(&c, "dan", one, "p1").unwrap());
    assert!(!guest_may_reach(&c, "dan", one, "p3").unwrap());
    assert!(!guest_may_reach(&c, "dan", other, "p4").unwrap());
    // A project taken out of the context, and a chat that ended, are out of reach at once.
    set_chat_context(&c, one, false, &projects(&["p2"])).unwrap();
    assert!(!guest_may_reach(&c, "dan", one, "p1").unwrap());
    end_chat(&c, two).unwrap();
    assert_eq!(guest_projects(&c, "dan").unwrap(), projects(&["p2"]));
    assert!(!is_guest_of(&c, "dan", two).unwrap());
}

#[test]
fn an_all_chat_covers_every_project_including_ones_added_later_and_stores_none() {
    let c = memory_db();
    let early = crate::db::create_project(&c, "Early").unwrap().id;
    let chat = new_chat(&c, "Everything", true, &projects(&["ignored"])).unwrap();
    assert!(chat.all);
    assert!(chat.projects.is_empty());
    assert!(chat_projects(&c, chat.id).unwrap().is_empty());
    assert_eq!(chat_scope(&c, chat.id).unwrap(), [early.clone()]);
    invite(&c, chat.id, "dan", "Dan").unwrap();
    let later = crate::db::create_project(&c, "Later").unwrap().id;
    let archived = crate::db::create_project(&c, "Old").unwrap().id;
    c.execute(
        "UPDATE projects SET archived = 1 WHERE id = ?1",
        [&archived],
    )
    .unwrap();
    for p in [&early, &later, &archived] {
        assert!(guest_may_reach(&c, "dan", chat.id, p).unwrap(), "{p}");
        assert!(guest_projects(&c, "dan").unwrap().contains(p), "{p}");
    }
    assert!(!guest_may_reach(&c, "priya", chat.id, &early).unwrap());
    // Turning All off goes back to the stored list.
    set_chat_context(&c, chat.id, false, std::slice::from_ref(&early)).unwrap();
    assert!(!open_chat(&c, chat.id).unwrap().all);
    assert_eq!(chat_scope(&c, chat.id).unwrap(), [early.clone()]);
    assert!(!guest_may_reach(&c, "dan", chat.id, &later).unwrap());
    assert_eq!(guest_projects(&c, "dan").unwrap(), [early]);
    end_chat(&c, chat.id).unwrap();
    assert!(chat_scope(&c, chat.id).unwrap_err().contains("ended"));
}

#[test]
fn a_device_is_added_with_its_access_and_can_be_removed() {
    let c = memory_db();
    assert_eq!(device(&c, "KEY").unwrap(), None);
    add_device(&c, "KEY", "iPhone", "full").unwrap();
    add_device(&c, "KEY", "renamed", "read").unwrap();
    let d = device(&c, "KEY").unwrap().unwrap();
    assert_eq!((d.name.as_str(), d.access.as_str()), ("renamed", "read"));
    assert_eq!(devices(&c).unwrap().len(), 1);
    assert!(add_device(&c, "OTHER", "x", "asking")
        .unwrap_err()
        .contains("not an access"));
    remove_device(&c, "KEY").unwrap();
    assert!(devices(&c).unwrap().is_empty());
}

#[test]
fn a_device_asks_once_and_keeps_its_answer() {
    let c = memory_db();
    assert!(set_device_access(&c, "KEY", "read")
        .unwrap_err()
        .contains("not known"));
    assert!(ask_access(&c, "KEY", "iPad").unwrap());
    assert!(!ask_access(&c, "KEY", "iPad").unwrap());
    assert_eq!(device(&c, "KEY").unwrap().unwrap().access, "asking");
    assert!(set_device_access(&c, "KEY", "asking")
        .unwrap_err()
        .contains("not an access"));
    set_device_access(&c, "KEY", "refused").unwrap();
    assert!(!ask_access(&c, "KEY", "iPad").unwrap());
    assert_eq!(device(&c, "KEY").unwrap().unwrap().access, "refused");
}

#[test]
fn a_pairing_code_works_once_and_not_after_its_time() {
    let c = memory_db();
    add_pairing_code(&c, "CODE", "read").unwrap();
    assert!(add_pairing_code(&c, "BAD", "refused").is_err());
    assert_eq!(
        take_pairing_code(&c, "CODE").unwrap().as_deref(),
        Some("read")
    );
    assert_eq!(take_pairing_code(&c, "CODE").unwrap(), None);
    add_pairing_code(&c, "OLD", "full").unwrap();
    c.execute(
        "UPDATE pairing_codes SET created_at = '2000-01-01T00:00:00.000Z'",
        [],
    )
    .unwrap();
    assert_eq!(take_pairing_code(&c, "OLD").unwrap(), None);
    assert_eq!(
        c.query_row("SELECT COUNT(*) FROM pairing_codes", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        0
    );
}

#[test]
fn an_invite_link_works_once_for_a_chat_with_something_to_show() {
    let c = memory_db();
    let empty = new_chat(&c, "Empty", false, &[]).unwrap().id;
    assert!(add_invite_link(&c, empty, "CODE")
        .unwrap_err()
        .contains("Add a project"));
    let all = new_chat(&c, "All", true, &[]).unwrap().id;
    add_invite_link(&c, all, "CODE").unwrap();
    assert_eq!(take_invite_link(&c, "CODE").unwrap(), Some(all));
    assert_eq!(take_invite_link(&c, "CODE").unwrap(), None);
    add_invite_link(&c, all, "OLD").unwrap();
    c.execute(
        "UPDATE invite_links SET created_at = '2000-01-01T00:00:00.000Z'",
        [],
    )
    .unwrap();
    assert_eq!(take_invite_link(&c, "OLD").unwrap(), None);
    invite(&c, all, "GUESTKEY", "Dana").unwrap();
    assert_eq!(guest_name(&c, "GUESTKEY").unwrap().as_deref(), Some("Dana"));
}

#[test]
fn a_chat_keeps_its_newest_messages_oldest_first() {
    let c = memory_db();
    let id = new_chat(&c, "One", false, &[]).unwrap().id;
    let other = new_chat(&c, "Two", false, &[]).unwrap().id;
    let first = post(&c, id, "will@example.com", "Will", "hello", "message").unwrap();
    assert_eq!(
        (
            first.chat_id,
            first.author.as_str(),
            first.text.as_str(),
            first.kind.as_str()
        ),
        (id, "will@example.com", "hello", "message")
    );
    post(&c, other, OWNER, "Will", "elsewhere", "message").unwrap();
    for i in 0..CHAT_LIMIT {
        post(&c, id, CLAUDE, "Claude", &format!("answer {i}"), "claude").unwrap();
    }
    let all = chat(&c, id).unwrap();
    assert_eq!(all.len(), CHAT_LIMIT as usize);
    assert_eq!(all[0].text, "answer 0");
    assert_eq!(
        all.last().unwrap().text,
        format!("answer {}", CHAT_LIMIT - 1)
    );
    assert_eq!(
        chat(&c, other)
            .unwrap()
            .iter()
            .map(|m| m.text.as_str())
            .collect::<Vec<_>>(),
        ["elsewhere"]
    );
    assert_eq!(message(&c, first.id).unwrap(), first);
    assert!(message(&c, 99999).unwrap_err().contains("No chat message"));
}

#[test]
fn a_listed_chat_carries_its_newest_lines_by_id_and_author() {
    let c = memory_db();
    let id = new_chat(&c, "One", false, &[]).unwrap().id;
    let other = new_chat(&c, "Two", false, &[]).unwrap().id;
    assert!(open_chat(&c, id).unwrap().recent.is_empty());
    let first = post(&c, id, "daniel@example.com", "Daniel", "hi", "message").unwrap();
    post(&c, other, OWNER, "Will", "elsewhere", "message").unwrap();
    let answer = post(&c, id, CLAUDE, "Claude", "hello", "claude").unwrap();
    let listed = chats(&c).unwrap();
    assert_eq!(
        listed[0].recent,
        [
            Recent {
                id: first.id,
                author: "daniel@example.com".into()
            },
            Recent {
                id: answer.id,
                author: CLAUDE.into()
            }
        ]
    );
    assert_eq!(
        listed[1]
            .recent
            .iter()
            .map(|r| r.author.as_str())
            .collect::<Vec<_>>(),
        [OWNER]
    );
    for i in 0..RECENT_LIMIT {
        post(&c, id, OWNER, "Will", &format!("line {i}"), "message").unwrap();
    }
    let recent = open_chat(&c, id).unwrap().recent;
    assert_eq!(recent.len(), RECENT_LIMIT as usize);
    assert!(recent.windows(2).all(|w| w[0].id < w[1].id));
    assert!(recent.iter().all(|r| r.author == OWNER));
}

#[test]
fn nothing_is_posted_to_a_chat_that_ended() {
    let c = memory_db();
    let id = new_chat(&c, "One", false, &[]).unwrap().id;
    end_chat(&c, id).unwrap();
    assert!(post(&c, id, OWNER, "Will", "late", "message")
        .unwrap_err()
        .contains("No chat"));
}

#[test]
fn ending_a_chat_deletes_its_messages_invites_and_context_but_keeps_other_chats_and_devices() {
    let c = memory_db();
    let id = new_chat(&c, "One", false, &projects(&["p1"])).unwrap().id;
    let other = new_chat(&c, "Two", false, &projects(&["p2"])).unwrap().id;
    post(&c, id, OWNER, "Will", "hello", "message").unwrap();
    post(&c, other, OWNER, "Will", "stays", "message").unwrap();
    invite(&c, id, "daniel@example.com", "Daniel").unwrap();
    invite(&c, other, "priya@example.com", "Priya").unwrap();
    add_invite_link(&c, id, "LINK").unwrap();
    add_device(&c, "PHONE", "iPhone", "full").unwrap();

    end_chat(&c, id).unwrap();
    end_chat(&c, id).unwrap();

    assert!(chat(&c, id).unwrap().is_empty());
    assert!(invites(&c, id).unwrap().is_empty());
    assert!(!is_invited(&c, "daniel@example.com").unwrap());
    assert!(is_invited(&c, "priya@example.com").unwrap());
    assert_eq!(chat(&c, other).unwrap().len(), 1);
    assert_eq!(chat_projects(&c, other).unwrap(), projects(&["p2"]));
    assert_eq!(take_invite_link(&c, "LINK").unwrap(), None);
    assert_eq!(device(&c, "PHONE").unwrap().unwrap().access, "full");
}

#[test]
fn a_view_is_set_on_an_open_chat_and_counted_and_cleared_when_it_ends() {
    let c = memory_db();
    let chat = new_chat(&c, "Chat", false, &[]).unwrap().id;
    assert_eq!(
        (
            open_chat(&c, chat).unwrap().view,
            open_chat(&c, chat).unwrap().view_seq
        ),
        (None, 0)
    );
    let view = serde_json::json!({ "kind": "brief", "key": "7" });
    set_chat_view(&c, chat, &view).unwrap();
    set_chat_view(&c, chat, &view).unwrap();
    let opened = open_chat(&c, chat).unwrap();
    assert_eq!((opened.view, opened.view_seq), (Some(view.clone()), 2));
    end_chat(&c, chat).unwrap();
    assert!(set_chat_view(&c, chat, &view)
        .unwrap_err()
        .contains(&format!("No chat {chat}")));
    let ended: Option<String> = c
        .query_row("SELECT view FROM chats WHERE id = ?1", [chat], |r| r.get(0))
        .unwrap();
    assert_eq!(ended, None);
    assert!(set_chat_view(&c, 99, &view).is_err());
}

fn choices(list: &[&str]) -> Vec<String> {
    list.iter().map(|c| c.to_string()).collect()
}

/// A chat with Daniel invited, and his question in it put to a vote of Yes or No by the owner.
fn question(c: &Connection) -> (i64, ChatMessage, OpenVote) {
    let chat = new_chat(c, "Release", false, &[]).unwrap().id;
    invite(c, chat, "daniel@example.com", "Daniel").unwrap();
    let q = post(
        c,
        chat,
        "daniel@example.com",
        "Daniel",
        "Ship it today?",
        "message",
    )
    .unwrap();
    let vote = start_vote(
        c,
        chat,
        q.id,
        &choices(&["Yes", "No"]),
        5,
        OWNER,
        "Will",
        "Will",
    )
    .unwrap();
    (chat, q, vote)
}

fn time_out(c: &Connection) {
    c.execute(
        "UPDATE chat_votes SET ends_at = '2000-01-01T00:00:00.000Z'",
        [],
    )
    .unwrap();
}

#[test]
fn a_vote_is_open_with_its_question_and_choices_until_closed() {
    let c = memory_db();
    let (chat, q, vote) = question(&c);
    assert_eq!(
        (vote.message_id, vote.question.as_str(), vote.name.as_str()),
        (q.id, "Ship it today?", "Will")
    );
    assert_eq!(
        (vote.choices, vote.voted),
        (choices(&["Yes", "No"]), Vec::<String>::new())
    );
    assert!(vote.ends_at.as_str() > q.at.as_str());
    assert_eq!(open_votes(&c, chat).unwrap().len(), 1);
}

#[test]
fn a_line_has_one_open_vote_and_only_messages_are_put_to_one() {
    let c = memory_db();
    let (chat, q, vote) = question(&c);
    let start = |id| {
        start_vote(
            &c,
            chat,
            id,
            &choices(&["A", "B"]),
            5,
            OWNER,
            "Will",
            "Will",
        )
    };
    assert!(start(q.id).unwrap_err().contains("already"));
    close_vote(&c, chat, vote.id, false).unwrap();
    start(q.id).unwrap();
    let joined = post(&c, chat, CLAUDE, "Claude", "Claude joined", "added").unwrap();
    assert!(start(joined.id).unwrap_err().contains("Only a message"));
    assert!(start(9999).unwrap_err().contains("No chat message"));
    let answer = post(&c, chat, CLAUDE, "Claude", "Or tomorrow?", "claude").unwrap();
    assert!(start(answer.id).is_ok());
}

#[test]
fn a_vote_is_on_a_line_of_its_own_chat_and_the_chat_has_not_ended() {
    let c = memory_db();
    let (chat, q, _) = question(&c);
    let other = new_chat(&c, "Other", false, &[]).unwrap().id;
    let start = |chat| {
        start_vote(
            &c,
            chat,
            q.id,
            &choices(&["A", "B"]),
            5,
            OWNER,
            "Will",
            "Will",
        )
    };
    assert!(start(other).unwrap_err().contains("No chat message"));
    assert!(start(99).unwrap_err().contains("No chat 99"));
    end_chat(&c, chat).unwrap();
    assert!(start(chat)
        .unwrap_err()
        .contains(&format!("No chat {chat}")));
}

#[test]
fn a_vote_needs_two_to_ten_distinct_choices_and_a_time_limit_of_up_to_a_day() {
    let c = memory_db();
    let chat = new_chat(&c, "Release", false, &[]).unwrap().id;
    let q = post(&c, chat, OWNER, "Will", "Which?", "message").unwrap();
    let start = |list: &[&str], minutes| {
        start_vote(
            &c,
            chat,
            q.id,
            &choices(list),
            minutes,
            OWNER,
            "Will",
            "Will",
        )
    };
    assert!(start(&["Yes"], 5).unwrap_err().contains("2 to 10"));
    assert!(
        start(&["a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k"], 5)
            .unwrap_err()
            .contains("2 to 10")
    );
    assert!(start(&["Yes", " "], 5).unwrap_err().contains("empty"));
    assert!(start(&["Yes", " Yes "], 5)
        .unwrap_err()
        .contains("the same"));
    assert!(start(&["Yes", "No"], 0).unwrap_err().contains("1 to 1440"));
    assert!(start(&["Yes", "No"], MAX_VOTE_MINUTES + 1)
        .unwrap_err()
        .contains("1 to 1440"));
    assert_eq!(
        start(&[" Yes ", "No"], MAX_VOTE_MINUTES).unwrap().choices,
        choices(&["Yes", "No"])
    );
}

#[test]
fn each_person_votes_once_for_one_of_the_choices() {
    let c = memory_db();
    let (chat, _, vote) = question(&c);
    assert!(cast_ballot(&c, chat, vote.id, OWNER, "Will", "Maybe")
        .unwrap_err()
        .contains("not one of the choices"));
    cast_ballot(&c, chat, vote.id, OWNER, "Will", "Yes").unwrap();
    assert!(cast_ballot(&c, chat, vote.id, OWNER, "Will", "No")
        .unwrap_err()
        .contains("already"));
    assert_eq!(open_votes(&c, chat).unwrap()[0].voted, [OWNER]);
    assert!(cast_ballot(&c, chat, 9999, OWNER, "Will", "Yes")
        .unwrap_err()
        .contains("ended"));
}

#[test]
fn a_ballot_is_cast_only_in_the_votes_own_chat() {
    let c = memory_db();
    let (chat, _, vote) = question(&c);
    let other = new_chat(&c, "Other", false, &[]).unwrap().id;
    assert!(open_votes(&c, other).unwrap().is_empty());
    assert!(cast_ballot(&c, other, vote.id, OWNER, "Will", "Yes")
        .unwrap_err()
        .contains("ended"));
    assert!(open_votes(&c, chat).unwrap()[0].voted.is_empty());
}

#[test]
fn the_last_ballot_closes_the_vote_with_who_chose_what() {
    let c = memory_db();
    let (chat, _, vote) = question(&c);
    cast_ballot(&c, chat, vote.id, OWNER, "Will", "No").unwrap();
    assert!(!everyone_voted(&c, chat, vote.id).unwrap());
    cast_ballot(&c, chat, vote.id, "daniel@example.com", "Daniel", "No").unwrap();
    assert!(everyone_voted(&c, chat, vote.id).unwrap());
    let line = close_vote(&c, chat, vote.id, false).unwrap();
    assert_eq!(
        (
            line.chat_id,
            line.kind.as_str(),
            line.author.as_str(),
            line.name.as_str()
        ),
        (chat, "vote", OWNER, "Will")
    );
    let want = VoteResult {
        question: "Ship it today?".into(),
        timed_out: false,
        tallies: vec![
            Tally {
                choice: "Yes".into(),
                voters: vec![],
            },
            Tally {
                choice: "No".into(),
                voters: vec!["Will".into(), "Daniel".into()],
            },
        ],
        missed: vec![],
    };
    assert_eq!(line.vote, Some(want));
    assert!(open_votes(&c, chat).unwrap().is_empty());
    assert!(cast_ballot(&c, chat, vote.id, OWNER, "Will", "Yes")
        .unwrap_err()
        .contains("ended"));
    assert!(close_vote(&c, chat, vote.id, false)
        .unwrap_err()
        .contains("ended"));
    assert!(everyone_voted(&c, chat, vote.id)
        .unwrap_err()
        .contains("ended"));
}

#[test]
fn the_time_limit_closes_the_vote_naming_who_in_its_chat_did_not_vote() {
    let c = memory_db();
    let (chat, _, vote) = question(&c);
    invite(&c, chat, "priya@example.com", "Priya").unwrap();
    let other = new_chat(&c, "Other", false, &[]).unwrap().id;
    invite(&c, other, "sam@example.com", "Sam").unwrap();
    cast_ballot(&c, chat, vote.id, "daniel@example.com", "Daniel", "Yes").unwrap();
    close_due_votes(&c, chat).unwrap();
    assert_eq!(open_votes(&c, chat).unwrap().len(), 1, "not due yet");
    time_out(&c);
    close_due_votes(&c, other).unwrap();
    assert_eq!(
        open_votes(&c, chat).unwrap().len(),
        1,
        "another chat's poll leaves it open"
    );
    close_due_votes(&c, chat).unwrap();
    assert!(open_votes(&c, chat).unwrap().is_empty());
    let result = super::chat(&c, chat).unwrap().pop().unwrap().vote.unwrap();
    assert!(result.timed_out);
    assert_eq!(result.tallies[0].voters, ["Daniel"]);
    assert_eq!(result.missed, ["Will", "Priya"]);
}

#[test]
fn a_vote_line_with_unreadable_result_is_an_error() {
    let c = memory_db();
    let (chat, _, vote) = question(&c);
    let line = close_vote(&c, chat, vote.id, false).unwrap();
    c.execute("UPDATE chat_votes SET result = 'not json'", [])
        .unwrap();
    assert!(message(&c, line.id).is_err());
}

#[test]
fn ending_a_chat_deletes_its_votes_and_ballots_and_no_others() {
    let c = memory_db();
    let (chat, _, vote) = question(&c);
    cast_ballot(&c, chat, vote.id, OWNER, "Will", "Yes").unwrap();
    let (other, _, kept) = question(&c);
    cast_ballot(&c, other, kept.id, OWNER, "Will", "No").unwrap();
    end_chat(&c, chat).unwrap();
    assert!(open_votes(&c, chat).unwrap().is_empty());
    assert_eq!(open_votes(&c, other).unwrap()[0].voted, [OWNER]);
    let ballots: i64 = c
        .query_row("SELECT COUNT(*) FROM chat_ballots", [], |r| r.get(0))
        .unwrap();
    assert_eq!(ballots, 1);
}
