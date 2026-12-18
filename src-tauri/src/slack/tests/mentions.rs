use serde_json::{json, Value};

use super::super::format::readable;
use super::super::message::{kept, Me};
use super::super::people::{learn, member_of, name, name_from, profile_name, shown_name};
use super::super::poll::since;
use super::super::search::{group_members, hits, queries, thread_of, Test};

fn me() -> Me {
    Me {
        id: "U1".into(),
        groups: vec!["S9".into()],
    }
}

fn names(id: &str) -> String {
    match id {
        "U2" => "ann".into(),
        "U3" => "bob".into(),
        "U067DTF46VD" => "Akshar".into(),
        other => other.into(),
    }
}

fn found(matches: Value) -> Value {
    json!({ "ok": true, "messages": { "matches": matches } })
}

fn channel(id: &str, name: &str) -> Value {
    json!({ "id": id, "name": name, "is_im": false, "is_mpim": false })
}

#[test]
fn the_searches_are_me_direct_messages_then_each_group() {
    let q: Vec<(String, Test)> = queries(&me());
    assert_eq!(
        q,
        [
            ("<@U1>".to_string(), Test::Named),
            ("to:me".to_string(), Test::Direct),
            ("<@S9>".to_string(), Test::Named)
        ]
    );
}

#[test]
fn a_hit_must_name_me_or_my_group_and_not_be_mine() {
    let v = found(json!([
        { "ts": "1.1", "user": "U2", "text": "<@U1> look", "channel": channel("C1", "general"), "permalink": "https://a.slack.com/archives/C1/p1" },
        { "ts": "1.2", "user": "U2", "text": "<!subteam^S9|@eng> look", "channel": channel("C1", "general"), "permalink": "" },
        { "ts": "1.3", "user": "U2", "text": "a fuzzy match on U1", "channel": channel("C1", "general"), "permalink": "" },
        { "ts": "1.4", "user": "U1", "text": "<@U1> note to self", "channel": channel("C1", "general"), "permalink": "" },
        { "ts": "1.5", "user": "U2", "text": "<!here> all", "channel": channel("C1", "general"), "permalink": "" },
    ]));
    let ts: Vec<String> = hits(&v, &me(), Test::Named, &mut names)
        .into_iter()
        .map(|h| h.ts)
        .collect();
    assert_eq!(ts, ["1.1", "1.2"]);
}

#[test]
fn direct_hits_are_dms_and_group_dms_named_after_the_people() {
    let v = found(json!([
        { "ts": "2.1", "user": "U2", "text": "hi", "channel": { "id": "D1", "name": "U2", "is_im": true }, "permalink": "" },
        { "ts": "2.2", "user": "U3", "text": "hey", "channel": { "id": "G1", "name": "mpdm-ann--bob--will-1", "is_mpim": true }, "permalink": "" },
        { "ts": "2.3", "user": "U2", "text": "in a channel", "channel": channel("C1", "general"), "permalink": "" },
    ]));
    let found = hits(&v, &me(), Test::Direct, &mut names);
    let names: Vec<&str> = found.iter().map(|h| h.channel_name.as_str()).collect();
    assert_eq!(names, ["DM with ann", "Group DM with ann, bob, will"]);
    assert!(found.iter().all(|h| h.direct));
}

#[test]
fn the_thread_comes_from_the_link() {
    let v = found(json!([
        { "ts": "3.2", "user": "U2", "text": "<@U1>", "channel": channel("C1", "general"), "permalink": "https://a.slack.com/archives/C1/p3?thread_ts=3.1&cid=C1" },
        { "ts": "3.3", "user": "U2", "text": "<@U1>", "channel": channel("C1", "general"), "permalink": "https://a.slack.com/archives/C1/p3" },
    ]));
    let found = hits(&v, &me(), Test::Named, &mut names);
    assert_eq!(
        (
            found[0].thread_ts.as_str(),
            found[0].in_thread,
            found[0].channel_name.as_str()
        ),
        ("3.1", true, "#general")
    );
    assert_eq!(
        (found[1].thread_ts.as_str(), found[1].in_thread),
        ("3.3", false)
    );
    assert_eq!(
        thread_of("https://x/p1?cid=C1&thread_ts=9.9"),
        Some("9.9".into())
    );
    assert_eq!(thread_of("https://x/p1?thread_ts="), None);
}

#[test]
fn a_group_dm_name_lists_its_people() {
    assert_eq!(group_members("mpdm-ann--bob-1"), ["ann", "bob"]);
    assert_eq!(group_members("mpdm-ann--bob-x"), ["ann", "bob-x"]);
}

#[test]
fn only_hits_since_the_last_seen_less_ten_minutes_count_each_once_oldest_first() {
    let v = found(json!([
        { "ts": "1700000900.000000", "user": "U2", "text": "<@U1>", "channel": channel("C1", "general"), "permalink": "" },
        { "ts": "1700000500.000000", "user": "U2", "text": "<@U1>", "channel": channel("C1", "general"), "permalink": "" },
        { "ts": "1700000300.000000", "user": "U2", "text": "<@U1>", "channel": channel("C1", "general"), "permalink": "" },
        { "ts": "1700000900.000000", "user": "U2", "text": "<@U1>", "channel": channel("C1", "general"), "permalink": "" },
    ]));
    let ts: Vec<String> = since(
        hits(&v, &me(), Test::Named, &mut names),
        "1700001000.000000",
    )
    .into_iter()
    .map(|h| h.ts)
    .collect();
    assert_eq!(ts, ["1700000500.000000", "1700000900.000000"]);
}

#[test]
fn a_kept_message_is_readable_and_marks_a_mention() {
    let m = kept(
        &json!({ "ts": "1.1", "user": "U2", "text": "<@U1> &amp; <@U3>" }),
        &mut names,
        &me(),
        false,
    )
    .unwrap();
    assert_eq!(
        (m.name.as_str(), m.text.as_str(), m.mention),
        ("ann", "@U1 & @bob", true)
    );
    let plain = kept(
        &json!({ "ts": "1.2", "user": "U2", "text": "no one" }),
        &mut names,
        &me(),
        false,
    )
    .unwrap();
    assert!(!plain.mention);
    let direct = kept(
        &json!({ "ts": "1.3", "user": "U2", "text": "no one" }),
        &mut names,
        &me(),
        true,
    )
    .unwrap();
    assert!(direct.mention);
    let mine = kept(
        &json!({ "ts": "1.4", "user": "U1", "text": "<@U1>" }),
        &mut names,
        &me(),
        true,
    )
    .unwrap();
    assert!(!mine.mention);
    let bot = kept(
        &json!({ "ts": "1.5", "bot_id": "B1", "username": "deploybot", "text": "done" }),
        &mut names,
        &me(),
        false,
    )
    .unwrap();
    assert_eq!((bot.name.as_str(), bot.user.as_str()), ("deploybot", ""));
    assert!(kept(&json!({ "ts": "1.6", "user": "U2", "subtype": "channel_join", "text": "<@U2> has joined" }), &mut names, &me(), false).is_none());
    assert!(kept(
        &json!({ "ts": "1.7", "user": "U2", "text": " " }),
        &mut names,
        &me(),
        false
    )
    .is_none());
}

#[test]
fn a_kept_message_keeps_its_images_and_one_with_only_an_image_is_kept() {
    let files = json!([
        { "id": "F1", "name": "chart.png", "mimetype": "image/png", "url_private": "https://files.slack.com/files-pri/T1-F1/chart.png" },
        { "id": "F2", "name": "notes.pdf", "mimetype": "application/pdf", "url_private": "https://files.slack.com/files-pri/T1-F2/notes.pdf" },
        { "id": "F3", "mode": "hidden_by_limit" },
    ]);
    let m = kept(
        &json!({ "ts": "1.8", "user": "U2", "text": "", "files": files }),
        &mut names,
        &me(),
        false,
    )
    .unwrap();
    assert_eq!(
        m.files
            .iter()
            .map(|f| (f.id.as_str(), f.name.as_str(), f.mimetype.as_str()))
            .collect::<Vec<_>>(),
        [("F1", "chart.png", "image/png")]
    );
    assert_eq!(
        m.files[0].url,
        "https://files.slack.com/files-pri/T1-F1/chart.png"
    );
    assert!(kept(
        &json!({ "ts": "1.9", "user": "U2", "text": "", "files": [files[1]] }),
        &mut names,
        &me(),
        false
    )
    .is_none());
}

#[test]
fn my_groups_are_those_that_list_me() {
    let v = json!({ "usergroups": [{ "id": "S1", "users": ["U1", "U2"] }, { "id": "S2", "users": ["U2"] }, { "id": "S3" }] });
    assert_eq!(member_of(&v, "U1"), ["S1"]);
}

#[test]
fn a_name_is_the_display_name_else_the_full_name() {
    assert_eq!(
        shown_name(&json!({ "profile": { "display_name": "ann", "real_name": "Ann Lee" } })),
        Some("ann".into())
    );
    assert_eq!(
        shown_name(&json!({ "profile": { "display_name": " ", "real_name": "Ann Lee" } })),
        Some("Ann Lee".into())
    );
    assert_eq!(shown_name(&json!({})), None);
}

#[test]
fn a_name_may_be_only_in_the_normalized_fields() {
    assert_eq!(
        shown_name(
            &json!({ "profile": { "display_name": "", "real_name_normalized": "Ann Lee" } })
        ),
        Some("Ann Lee".into())
    );
    assert_eq!(
        shown_name(
            &json!({ "profile": { "display_name_normalized": "ann" }, "real_name": "Ann Lee" })
        ),
        Some("ann".into())
    );
    assert_eq!(
        shown_name(&json!({ "profile": {}, "name": "ann.lee" })),
        Some("ann.lee".into())
    );
}

#[test]
fn a_messages_own_copy_of_its_senders_profile_has_their_name() {
    let m =
        json!({ "user": "U9", "user_profile": { "real_name": "Nick DeFeo", "display_name": "" } });
    assert_eq!(profile_name(&m["user_profile"]), Some("Nick DeFeo".into()));
    assert_eq!(profile_name(&json!(null)), None);
}

#[test]
fn a_bare_user_id_after_an_at_sign_is_a_mention_too() {
    assert_eq!(
        readable("cc: @U067DTF46VD, and <@U2>", &mut names),
        "cc: @Akshar, and @ann"
    );
    assert_eq!(readable("@U067DTF46VD", &mut names), "@Akshar");
    assert_eq!(
        readable("ann@U067DTF46VD.com @USA @UNITEDSTATES @here", &mut names),
        "ann@U067DTF46VD.com @USA @UNITEDSTATES @here"
    );
}

#[test]
fn a_sender_named_in_a_message_is_known_by_that_name_without_asking_slack() {
    learn(
        &json!({ "user": "UL3ARN3D1", "user_profile": { "display_name_normalized": "Nick DeFeo" } }),
    );
    learn(&json!({ "user": "UL3ARN3D1", "user_profile": { "real_name": "Someone Else" } }));
    learn(&json!({ "user_profile": { "real_name": "No Id" } }));
    assert_eq!(
        name("no token: Slack is never asked", "UL3ARN3D1"),
        "Nick DeFeo"
    );
}

#[test]
fn a_name_slack_gives_is_kept_and_not_asked_for_again() {
    let mut asked = Vec::new();
    let mut ask = |user: &str| {
        asked.push(user.to_string());
        Ok(json!({ "user": { "profile": { "real_name": "Ann Lee" } } }))
    };
    assert_eq!(name_from("UN4MEKEPT1", &mut ask), "Ann Lee");
    assert_eq!(name_from("UN4MEKEPT1", &mut ask), "Ann Lee");
    assert_eq!(asked, ["UN4MEKEPT1"]);
}

#[test]
fn a_user_slack_refuses_or_has_no_name_for_stays_an_id_and_is_not_asked_for_again() {
    assert_eq!(
        name_from("UR3FUSED01", |_| Err(
            "Slack refused users.info: user_not_found".into()
        )),
        "UR3FUSED01"
    );
    assert_eq!(
        name_from("UR3FUSED01", |_| Ok(
            json!({ "user": { "profile": { "real_name": "Late" } } })
        )),
        "UR3FUSED01"
    );
    assert_eq!(
        name_from("UN0NAME001", |_| Ok(json!({ "user": {} }))),
        "UN0NAME001"
    );
    assert_eq!(
        name_from("UN0NAME001", |_| Ok(json!({ "user": { "name": "late" } }))),
        "UN0NAME001"
    );
}

#[test]
fn a_user_asked_about_while_slack_cannot_be_reached_is_asked_about_again() {
    assert_eq!(
        name_from("UUNREACH01", |_| Err("Could not reach Slack.".into())),
        "UUNREACH01"
    );
    assert_eq!(
        name_from("UUNREACH01", |_| Ok(json!({ "user": { "name": "back" } }))),
        "back"
    );
}
