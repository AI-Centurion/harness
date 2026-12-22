use super::*;

fn who(access: Access) -> Who {
    Who {
        access,
        peer: Peer {
            key: "daniel-key".into(),
            name: "Daniel".into(),
        },
    }
}

#[test]
fn a_reader_is_named_as_the_caller() {
    let mut args = serde_json::json!({ "id": 3 });
    name_caller(&mut args, &who(Access::Read)).unwrap();
    assert_eq!(
        args,
        serde_json::json!({ "id": 3, "caller": { "login": "daniel-key", "name": "Daniel" } })
    );
}

#[test]
fn nobody_names_a_caller_themselves() {
    let forged = serde_json::json!({ "caller": { "login": "will@x.com", "name": "Will" } });
    let mut args = forged.clone();
    name_caller(&mut args, &who(Access::Full)).unwrap();
    assert_eq!(args, serde_json::json!({}));
    let mut args = forged;
    name_caller(&mut args, &who(Access::Read)).unwrap();
    assert_eq!(args["caller"]["login"], "daniel-key");
}

#[test]
fn a_guest_is_named_as_the_caller() {
    let mut args = serde_json::json!({ "caller": { "login": "will@x.com", "name": "Will" } });
    name_caller(&mut args, &who(Access::Guest)).unwrap();
    assert_eq!(args["caller"]["login"], "daniel-key");
}

#[test]
fn arguments_must_be_an_object() {
    assert!(name_caller(&mut serde_json::json!([1]), &who(Access::Read)).is_err());
}

#[test]
fn a_reader_cannot_type_into_or_resize_a_terminal() {
    let input = || Input {
        data: Some("rm -rf ~\r".into()),
        ping: Some(true),
        rows: Some(40),
        cols: Some(100),
    };
    assert_eq!(allowed(input(), Access::Full), input());
    assert_eq!(
        allowed(input(), Access::Read),
        Input {
            data: None,
            ping: Some(true),
            rows: None,
            cols: None
        }
    );
}

fn memory_db() -> Connection {
    crate::db::open(":memory:").unwrap()
}

#[test]
fn sharing_is_on_until_switched_off() {
    let c = memory_db();
    let s = read(&c).unwrap();
    assert!(s.sharing && !s.phone && s.linked());
    db::set_setting(&c, SHARING, "false").unwrap();
    let s = read(&c).unwrap();
    assert!(!s.sharing && !s.linked());
    db::set_setting(&c, ON, "true").unwrap();
    let s = read(&c).unwrap();
    assert!(s.phone && s.linked());
    db::set_setting(&c, SHARING, "true").unwrap();
    assert!(sharing_on(&c).unwrap());
}

#[test]
fn without_sharing_only_devices_with_full_access_get_in() {
    for d in [
        Decision::Grant(Access::Read),
        Decision::Grant(Access::Guest),
        Decision::Ask,
    ] {
        assert_eq!(unshared(d.clone(), true), d);
        assert_eq!(unshared(d, false), Decision::Refuse);
    }
    for d in [Decision::Grant(Access::Full), Decision::Refuse] {
        assert_eq!(unshared(d.clone(), false), d);
    }
}

fn guest_world() -> (Connection, String, String, i64) {
    let c = memory_db();
    let a = db::create_project(&c, "A").unwrap().id;
    let b = db::create_project(&c, "B").unwrap().id;
    let chat = shared::new_chat(&c, "About A", false, std::slice::from_ref(&a))
        .unwrap()
        .id;
    shared::invite(&c, chat, "daniel-key", "Daniel").unwrap();
    (c, a, b, chat)
}

fn prepare(
    c: &Connection,
    access: Access,
    cmd: &str,
    args: serde_json::Value,
) -> Result<Prepared, (StatusCode, String)> {
    prepare_call(c, &who(access), cmd, args.to_string().as_bytes(), |f| f)
}

fn refused(r: Result<Prepared, (StatusCode, String)>) -> String {
    match r {
        Err((StatusCode::FORBIDDEN, e)) => e,
        Err((status, e)) => panic!("{status}: {e}"),
        Ok(_) => panic!("ran"),
    }
}

#[test]
fn a_guest_call_outside_their_chats_is_refused() {
    let (c, a, b, chat) = guest_world();
    assert!(matches!(
        prepare(
            &c,
            Access::Guest,
            "list_queue",
            serde_json::json!({ "project": a })
        ),
        Ok(Prepared::Run(_))
    ));
    // A project outside the chat's context.
    assert_eq!(
        refused(prepare(
            &c,
            Access::Guest,
            "list_queue",
            serde_json::json!({ "project": b })
        )),
        "That is not in any of your chats."
    );
    // Another chat's id.
    let other = shared::new_chat(&c, "About B", false, std::slice::from_ref(&b))
        .unwrap()
        .id;
    assert_eq!(
        refused(prepare(
            &c,
            Access::Guest,
            "chat_messages",
            serde_json::json!({ "chat": other })
        )),
        "That is not in any of your chats."
    );
    // A Private command.
    assert!(refused(prepare(
        &c,
        Access::Guest,
        "get_settings",
        serde_json::json!({})
    ))
    .contains("not open to people invited to a chat"));
    // A project removed mid-session.
    shared::set_chat_context(&c, chat, false, &[]).unwrap();
    assert_eq!(
        refused(prepare(
            &c,
            Access::Guest,
            "list_queue",
            serde_json::json!({ "project": a })
        )),
        "That is not in any of your chats."
    );
}

#[test]
fn the_owners_read_device_reaches_every_project() {
    let (c, a, b, _) = guest_world();
    for p in [&a, &b] {
        let Ok(Prepared::Run(args)) = prepare(
            &c,
            Access::Read,
            "list_queue",
            serde_json::json!({ "project": p }),
        ) else {
            panic!("refused")
        };
        assert_eq!(args["caller"]["login"], "daniel-key");
    }
    assert!(matches!(
        prepare(&c, Access::Read, "save_seen", serde_json::json!({})),
        Ok(Prepared::Skip)
    ));
    assert!(matches!(
        prepare(
            &c,
            Access::Read,
            "list_queue",
            serde_json::json!({ "project": "not a project" })
        ),
        Ok(Prepared::Run(_))
    ));
}

#[test]
fn a_call_with_bad_arguments_is_a_bad_request() {
    let c = memory_db();
    let bad = |body: &[u8]| {
        prepare_call(&c, &who(Access::Full), "list_queue", body, |f| f)
            .err()
            .map(|(s, _)| s)
    };
    assert_eq!(bad(b"not json"), Some(StatusCode::BAD_REQUEST));
    assert_eq!(bad(b"[1]"), Some(StatusCode::BAD_REQUEST));
}

#[test]
fn a_guest_list_keeps_only_their_projects() {
    let (c, a, b, _) = guest_world();
    let list = serde_json::json!([{ "id": a }, { "id": b }]).to_string();
    let kept = guest_answer(&c, &who(Access::Guest), "list_projects", list.clone()).unwrap();
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&kept).unwrap(),
        serde_json::json!([{ "id": a }])
    );
    // The owner's devices get the whole list, and a guest gets any other answer as it is.
    assert_eq!(
        guest_answer(&c, &who(Access::Read), "list_projects", list.clone()).unwrap(),
        list
    );
    assert_eq!(
        guest_answer(&c, &who(Access::Guest), "list_queue", list.clone()).unwrap(),
        list
    );
    assert!(guest_answer(&c, &who(Access::Guest), "list_projects", "not json".into()).is_err());
}

#[test]
fn guests_never_watch_a_terminal() {
    assert_eq!(
        may_watch_terminals(Access::Guest),
        Err("Terminals are not open to people invited to a chat.")
    );
    assert_eq!(
        may_watch_terminals(Access::None),
        Err("This device has no access.")
    );
    assert_eq!(may_watch_terminals(Access::Read), Ok(()));
    assert_eq!(may_watch_terminals(Access::Full), Ok(()));
}
