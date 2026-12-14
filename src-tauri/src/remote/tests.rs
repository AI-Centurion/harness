use super::*;
use crate::db::shared::Device;

fn peer(login: &str) -> Peer {
    Peer { device: Device { id: "n1".into(), login: login.into(), name: "pixel".into(), os: "android".into() }, name: "Daniel".into() }
}

fn who(access: Access) -> Who {
    Who { access, peer: Some(peer("daniel@x.com")), owner: Some("will@x.com".into()) }
}

#[test]
fn granted_requests_pass_on_any_path() {
    for access in [Access::Read, Access::Full] {
        assert_eq!(admit(&Decision::Grant(access), false, "/call/list_queue", None, true), Admit::Pass(access));
    }
}

#[test]
fn without_access_only_pairing_and_public_files_pass() {
    for d in [Decision::Refuse, Decision::Ask, Decision::Pair] {
        assert_eq!(admit(&d, false, "/pair", None, false), Admit::Pass(Access::None));
        assert_eq!(admit(&d, true, "/manifest.json", None, false), Admit::Pass(Access::None));
        assert_eq!(admit(&d, false, "/manifest.json", None, false), Admit::Refuse);
        assert_eq!(admit(&d, true, "/call/list_queue", Some(true), false), Admit::Refuse);
        assert_eq!(admit(&d, false, "/", None, false), Admit::Refuse);
    }
}

#[test]
fn the_pairing_page_says_why() {
    let page = |d, sent, stranger| admit(&d, true, "/", sent, stranger);
    assert_eq!(page(Decision::Ask, None, false), Admit::PairPage(ASKING_NOTE));
    assert_eq!(page(Decision::Pair, Some(true), false), Admit::PairPage(""));
    assert_eq!(page(Decision::Refuse, Some(false), true), Admit::PairPage(NOT_INVITED_NOTE));
    assert_eq!(page(Decision::Refuse, Some(false), false), Admit::PairPage(REFUSED_NOTE));
    assert_eq!(page(Decision::Refuse, None, false), Admit::PairPage(""));
}

#[test]
fn a_reader_is_named_as_the_caller() {
    let mut args = serde_json::json!({ "id": 3 });
    name_caller(&mut args, &who(Access::Read)).unwrap();
    assert_eq!(args, serde_json::json!({ "id": 3, "caller": { "login": "daniel@x.com", "name": "Daniel" } }));
}

#[test]
fn nobody_names_a_caller_themselves() {
    let forged = serde_json::json!({ "caller": { "login": "will@x.com", "name": "Will" } });
    let mut args = forged.clone();
    name_caller(&mut args, &who(Access::Full)).unwrap();
    assert_eq!(args, serde_json::json!({}));
    let mut args = forged;
    name_caller(&mut args, &who(Access::Read)).unwrap();
    assert_eq!(args["caller"]["login"], "daniel@x.com");
}

#[test]
fn arguments_must_be_an_object() {
    assert!(name_caller(&mut serde_json::json!([1]), &who(Access::Read)).is_err());
}

#[test]
fn a_reader_cannot_type_into_or_resize_a_terminal() {
    let input = || Input { data: Some("rm -rf ~\r".into()), ping: Some(true), rows: Some(40), cols: Some(100) };
    assert_eq!(allowed(input(), Access::Full), input());
    assert_eq!(allowed(input(), Access::Read), Input { data: None, ping: Some(true), rows: None, cols: None });
}

#[test]
fn only_the_owners_devices_pair() {
    let mut w = who(Access::None);
    assert!(pairable(&w).is_err());
    w.peer = Some(peer("will@x.com"));
    assert_eq!(pairable(&w).unwrap().device.id, "n1");
    w.owner = None;
    assert!(pairable(&w).is_err());
    w.peer = None;
    assert!(pairable(&w).is_err());
}

fn memory_db() -> Connection {
    crate::db::open(":memory:").unwrap()
}

#[test]
fn sharing_is_on_until_switched_off() {
    let c = memory_db();
    let s = read(&c).unwrap();
    assert!(s.sharing && !s.phone && s.listening());
    db::set_setting(&c, SHARING, "false").unwrap();
    let s = read(&c).unwrap();
    assert!(!s.sharing && !s.listening());
    db::set_setting(&c, ON, "true").unwrap();
    db::set_setting(&c, TOKEN, "t").unwrap();
    let s = read(&c).unwrap();
    assert!(s.phone && s.listening());
    assert_eq!(s.token, "t");
    db::set_setting(&c, SHARING, "true").unwrap();
    assert!(sharing_on(&c).unwrap());
}

#[test]
fn without_sharing_only_token_holders_get_in() {
    for d in [Decision::Grant(Access::Read), Decision::Ask] {
        assert_eq!(unshared(d.clone(), true), d);
        assert_eq!(unshared(d, false), Decision::Refuse);
    }
    for d in [Decision::Grant(Access::Full), Decision::Pair, Decision::Refuse] {
        assert_eq!(unshared(d.clone(), false), d);
    }
}

#[test]
fn the_https_address_starts_with_phone_access_and_stops_without_it() {
    // phone, was, restarted, listening, https
    assert_eq!(https_step(true, false, false, true, false), HttpsStep::Start);
    assert_eq!(https_step(true, true, true, true, false), HttpsStep::Start);
    assert_eq!(https_step(true, true, false, true, false), HttpsStep::Keep);
    assert_eq!(https_step(true, false, true, false, false), HttpsStep::Keep);
    assert_eq!(https_step(true, true, true, true, true), HttpsStep::Keep);
    assert_eq!(https_step(false, true, false, true, true), HttpsStep::Stop);
    assert_eq!(https_step(false, false, true, true, false), HttpsStep::Keep);
}
