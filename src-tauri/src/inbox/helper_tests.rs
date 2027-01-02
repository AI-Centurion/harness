use std::path::PathBuf;
use std::sync::LazyLock;
use std::time::Instant;

use super::*;

/// Stands in for a helper program: links an account, sends one message, then answers each command. The shell gives it
/// the helper's folder as `$0` and the link argument as `$1`.
const PROGRAM: &str = r#"
echo "$1" > "$0/link-argument"
echo '{"type":"linked"}'
echo 'not JSON'
echo '{"type":"something new"}'
echo '{"type":"update","conversations":[{"address":"maria","name":"Maria","group":false}],"messages":[{"conversation":"maria","id":"m1","sender":"maria","from_me":false,"read":false,"kind":"image","text":"","file_name":"","mime":"image/png","sent_at":1,"service_data":"key"}]}'
echo '{"type":"update","messages":"not a list"}'
echo '{"type":"state","state":"connected","account":"+44 20"}'
while read -r command; do
    echo "$command" >> "$0/commands"
    request=$(echo "$command" | sed -n 's/.*"request":\([0-9]*\).*/\1/p')
    case "$command" in
        *'"text":"never"'*) ;;
        *'"text":"refuse"'*) echo "{\"type\":\"answer\",\"request\":$request,\"error\":\"Maria blocked you.\"}" ;;
        *'"type":"download"'*) echo picture > "$0/photo"; echo "{\"type\":\"answer\",\"request\":$request,\"file\":\"$0/photo\"}" ;;
        *) echo "{\"type\":\"answer\",\"request\":$request}" ;;
    esac
done
"#;

static SERVICE: Service = Service {
    id: "test-service",
    name: "Test Service",
    source: HelperSource::CargoPackage("none"),
    arguments: &["-c", PROGRAM],
    link_argument: Some("link"),
    environment: None,
};

fn database() -> Db {
    let c = db::open(":memory:").unwrap();
    store::create_tables(&c).unwrap();
    Mutex::new(c)
}

fn temporary_folder() -> PathBuf {
    let folder = std::env::temp_dir().join(format!("harness-helper-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

/// Runs the program while `talk` talks to it, then ends it; gives what `talk` returned.
fn while_running<T>(helper: &Helper, db: &Db, folder: &Path, talk: impl FnOnce() -> T) -> T {
    std::thread::scope(|threads| {
        let run = threads.spawn(|| helper.run_program(db, Path::new("/bin/sh"), folder));
        let started = Instant::now();
        while helper.status().state != "connected" && !run.is_finished() && started.elapsed() < Duration::from_secs(20) {
            std::thread::sleep(Duration::from_millis(5));
        }
        let result = talk();
        helper.stop(None);
        run.join().unwrap().unwrap();
        result
    })
}

#[test]
fn a_helper_links_an_account_saves_its_messages_and_carries_out_commands() {
    let (db, folder, helper) = (database(), temporary_folder(), Helper::new(&SERVICE));
    assert!(!helper.is_ready() && !helper.is_linked(&db));
    let (status, ready, sent, refused, read, downloaded, sent_file) = while_running(&helper, &db, &folder, || {
        let conversation = with_db(&db, store::conversations).unwrap().remove(0);
        let messages = with_db(&db, |c| store::messages(c, conversation.id, 10)).unwrap();
        (
            helper.status(),
            helper.is_ready(),
            helper.send(&conversation, "hello"),
            helper.send(&conversation, "refuse"),
            helper.mark_read(&conversation, &messages),
            helper.download(&conversation, &messages[0]),
            helper.send_file(&conversation, Path::new("/made-up/3f2a"), "notes.txt", "The notes"),
        )
    });
    assert_eq!((status.state.as_str(), status.account.as_deref(), ready), ("connected", Some("+44 20"), true));
    assert!(helper.is_linked(&db));
    assert_eq!((sent, refused, read), (Ok(()), Err("Maria blocked you.".into()), Ok(())));
    assert_eq!(downloaded.map(|f| f.path), Ok(folder.join("photo.png")));
    assert_eq!(std::fs::read_to_string(folder.join("link-argument")).unwrap(), "link\n");
    let commands: Vec<Value> = std::fs::read_to_string(folder.join("commands")).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    assert_eq!(commands[0], json!({ "type": "send", "conversation": "maria", "text": "hello", "request": 1 }));
    assert_eq!(commands[2]["messages"], json!([{ "id": "m1", "service_data": "key" }]));
    assert_eq!(sent_file, Ok(()));
    assert_eq!(commands[4], json!({ "type": "send_file", "conversation": "maria", "file": "/made-up/3f2a", "file_name": "notes.txt", "text": "The notes", "request": 5 }));
    assert_eq!(helper.status().state, "unlinked");
}

#[test]
fn a_file_send_waits_for_its_answer_until_the_helper_stops() {
    let (db, folder, helper) = (database(), temporary_folder(), Helper::new(&SERVICE));
    let sent = while_running(&helper, &db, &folder, || {
        let conversation = with_db(&db, store::conversations).unwrap().remove(0);
        std::thread::scope(|threads| {
            let sending = threads.spawn(|| helper.send_file(&conversation, Path::new("/made-up/3f2a"), "big.mov", "never"));
            std::thread::sleep(Duration::from_millis(200));
            assert!(!sending.is_finished());
            helper.stop(None);
            sending.join().unwrap()
        })
    });
    assert_eq!(sent, Err("Test Service did not answer.".into()));
}

#[test]
fn unlinking_removes_harnesss_copy_of_the_chats() {
    let (db, folder, helper) = (database(), temporary_folder(), Helper::new(&SERVICE));
    while_running(&helper, &db, &folder, || helper.unlink(&db)).unwrap();
    assert!(!helper.is_linked(&db));
    assert!(with_db(&db, store::conversations).unwrap().is_empty());
}

#[test]
fn an_account_stays_linked_when_its_helper_cannot_be_told_to_unlink() {
    let (db, helper) = (database(), Helper::new(&SERVICE));
    helper.set_linked(&db, true);
    assert_eq!(helper.unlink(&db), Err("Test Service is not connected.".into()));
    assert!(helper.is_linked(&db));
}

#[test]
fn cancelling_a_link_shows_no_error_and_a_phone_that_unlinks_is_forgotten() {
    let (db, helper) = (database(), Helper::new(&SERVICE));
    helper.on_event(&db, json!({ "type": "state", "state": "linking", "code": "QR", "emoji": "🐙" }));
    assert_eq!((helper.status().code.as_deref(), helper.status().emoji.as_deref()), (Some("QR"), Some("🐙")));
    helper.unlink(&db).unwrap();
    assert_eq!((helper.status().state.as_str(), helper.status().code, helper.status().error), ("unlinked", None, None));
    helper.set_linked(&db, true);
    helper.on_event(&db, json!({ "type": "state", "state": "unlinked", "error": "The phone unlinked Harness." }));
    assert!(!helper.is_linked(&db));
    assert_eq!(helper.status().error.as_deref(), Some("The phone unlinked Harness."));
}

#[test]
fn a_program_that_is_missing_says_so() {
    let (db, folder, helper) = (database(), temporary_folder(), Helper::new(&SERVICE));
    let error = helper.run_program(&db, &folder.join("none"), &folder).unwrap_err();
    assert!(error.starts_with("Could not start the Test Service helper:"), "{error}");
}

/// Writes the key it was started with to `key` in its folder.
static SERVICE_WITH_A_KEY: Service = Service {
    id: "test-service",
    name: "Test Service",
    source: HelperSource::CargoPackage("none"),
    arguments: &["-c", r#"echo "$TEST_KEY" > "$0/key""#],
    link_argument: None,
    environment: Some(|_| Ok(vec![("TEST_KEY", "made-up key".into())])),
};

static SERVICE_WITHOUT_ITS_KEY: Service =
    Service { environment: Some(|_| Err("Add the key first.".into())), source: HelperSource::CargoPackage("none"), ..SERVICE_WITH_A_KEY };

#[test]
fn a_helper_gets_its_keys_in_its_environment_and_does_not_start_without_them() {
    let (db, folder) = (database(), temporary_folder());
    Helper::new(&SERVICE_WITH_A_KEY).run_program(&db, Path::new("/bin/sh"), &folder).unwrap();
    assert_eq!(std::fs::read_to_string(folder.join("key")).unwrap(), "made-up key\n");
    let missing = Helper::new(&SERVICE_WITHOUT_ITS_KEY).run_program(&db, Path::new("/bin/sh"), &folder.join("none"));
    assert_eq!(missing, Err("Add the key first.".into()));
}

#[test]
fn the_password_hint_shows_only_while_the_password_is_asked_for() {
    let (db, helper) = (database(), Helper::new(&SERVICE));
    helper.on_event(&db, json!({ "type": "state", "state": "password", "password_hint": "a horse" }));
    assert_eq!((helper.status().state.as_str(), helper.status().password_hint.as_deref()), ("password", Some("a horse")));
    helper.on_event(&db, json!({ "type": "linked" }));
    assert_eq!(helper.status().password_hint, None);
}

#[test]
fn each_service_has_its_own_name_and_id() {
    let all: [&LazyLock<Helper>; 7] = [&super::super::WHATSAPP, &super::super::GOOGLE_MESSAGES, &super::super::INSTAGRAM, &super::super::MESSENGER, &super::super::TELEGRAM, &super::super::DISCORD, &super::super::LINKEDIN];
    let names_and_ids = [("WhatsApp", "whatsapp"), ("Google Messages", "google_messages"), ("Instagram", "instagram"), ("Messenger", "messenger"), ("Telegram", "telegram"), ("Discord", "discord"), ("LinkedIn", "linkedin")];
    assert_eq!(all.map(|h| (h.name(), h.service.id)), names_and_ids);
    assert!(all.iter().all(|h| !h.is_running()));
}
