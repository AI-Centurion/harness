use std::path::{Path, PathBuf};

use super::encrypt::{derive, encrypt_file, HEADER_LEN, MAGIC, TAG_LEN};
use super::job::{add_to_system, claim_night, record, write_copies};
use super::snapshot::{looks_secret, Secret, SECRETS};
use super::*;

/// A new empty folder for one test.
fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("harness-backup-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Decrypts an encrypted copy with nothing but the passphrase, reading the rest from its header.
fn decrypt(file: &[u8], passphrase: &str) -> Result<Vec<u8>, String> {
    use openssl::symm::{decrypt_aead, Cipher};
    let (header, rest) = file.split_at(HEADER_LEN);
    assert_eq!(&header[..16], MAGIC);
    let n = |i: usize| u32::from_be_bytes(header[16 + 4 * i..20 + 4 * i].try_into().unwrap());
    let (salt, nonce) = header[28..].split_at(16);
    let key = derive(passphrase, salt, n(0), n(1), n(2))?;
    let (sealed, tag) = rest.split_at(rest.len() - TAG_LEN);
    decrypt_aead(
        Cipher::aes_256_gcm(),
        &key,
        Some(nonce),
        header,
        sealed,
        tag,
    )
    .map_err(|e| e.to_string())
}

/// What an .xz file holds.
fn unxz(file: &[u8]) -> Vec<u8> {
    use std::io::Read;
    let mut out = Vec::new();
    liblzma::read::XzDecoder::new(file)
        .read_to_end(&mut out)
        .unwrap();
    out
}

/// A database at `path` holding each kind of secret, a cached pull request page, and an ordinary setting.
fn database_with_secrets(path: &Path) {
    let c = db::open(path).unwrap();
    c.execute_batch("PRAGMA journal_mode = WAL").unwrap();
    c.execute(
        "INSERT INTO push_subscriptions (endpoint, p256dh, auth, label, added_at) VALUES ('https://push.example/SECRET-ENDPOINT', 'SECRET-P256', 'SECRET-AUTH', 'phone', 'now')",
        [],
    )
    .unwrap();
    db::save_pr_view(&c, "/repo", 1, "CACHED-PAGE").unwrap();
    for (key, value) in [
        ("relay_noise_key", "SECRET-NOISE"),
        ("push_vapid_key", "SECRET-VAPID"),
        ("claude_accounts", "[\"SECRET-NAME\"]"),
        ("some_new_api_token", "SECRET-NEW"),
        ("model", "opus"),
    ] {
        db::set_setting(&c, key, value).unwrap();
    }
}

#[test]
fn the_plain_copy_has_every_secret_blanked_and_the_encrypted_copy_keeps_them() {
    let dir = temp("plain");
    let live = dir.join("harness.db");
    database_with_secrets(&live);
    let work = dir.join("work");
    std::fs::create_dir_all(&work).unwrap();
    let (copy, encrypted) = write_copies(&live, &work, "the key").unwrap();
    let whole = unxz(&decrypt(&std::fs::read(&encrypted).unwrap(), "the key").unwrap());
    assert!(
        whole.windows(12).any(|w| w == b"SECRET-NOISE"),
        "the encrypted copy must hold the secrets"
    );
    let bytes = unxz(&std::fs::read(&copy).unwrap());
    assert!(
        !bytes.windows(6).any(|w| w == b"SECRET"),
        "a secret is left in the plain copy's file"
    );
    for (name, file) in [("encrypted", &whole), ("plain", &bytes)] {
        assert!(
            !file.windows(11).any(|w| w == b"CACHED-PAGE"),
            "a cached page is left in the {name} copy"
        );
    }
    let opened = dir.join("opened.db");
    std::fs::write(&opened, &bytes).unwrap();
    let c = Connection::open(&opened).unwrap();
    assert_eq!(
        db::get_setting(&c, "model").unwrap().as_deref(),
        Some("opus")
    );
    assert_eq!(
        db::get_setting(&c, "relay_noise_key").unwrap().as_deref(),
        Some("")
    );
    let phones: i64 = c
        .query_row("SELECT count(*) FROM push_subscriptions", [], |r| r.get(0))
        .unwrap();
    assert_eq!(phones, 0);
    assert!(
        !work.join("harness.db-wal").exists(),
        "the copy must be one file"
    );
}

/// Names that look like a secret's and are not one.
/// `devices.key` is a device's public key.
const NOT_SECRETS: &[&str] = &["settings.key", "chat_deliveries.key", "devices.key"];

#[test]
fn every_table_or_column_that_looks_secret_is_blanked_or_known_not_to_be() {
    let c = db::open(":memory:").unwrap();
    let names: Vec<(String, String)> = c
        .prepare("SELECT m.name, p.name FROM sqlite_master m JOIN pragma_table_info(m.name) p WHERE m.type = 'table'")
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    let blanked = |table: &str| {
        SECRETS
            .iter()
            .any(|s| matches!(s, Secret::Table(t) if *t == table))
    };
    let unlisted: Vec<String> = names
        .iter()
        .filter(|(table, column)| (looks_secret(table) || looks_secret(column)) && !blanked(table))
        .map(|(table, column)| format!("{table}.{column}"))
        .filter(|n| !NOT_SECRETS.contains(&n.as_str()))
        .collect();
    assert!(unlisted.is_empty(), "add these to snapshot.rs `SECRETS`, or to `NOT_SECRETS` here if they hold no secret: {unlisted:?}");
}

#[test]
fn a_setting_key_with_a_secret_word_looks_secret() {
    assert!(
        looks_secret("remote_token")
            && looks_secret("push_vapid_key")
            && looks_secret("slack:api-secret")
    );
    assert!(!looks_secret("keep_awake") && !looks_secret("author") && !looks_secret("monkey"));
}

#[test]
fn the_encrypted_copy_decrypts_with_the_key_alone() {
    let dir = temp("encrypt");
    let plain = dir.join("db");
    let content: Vec<u8> = (0..3_000_000u32).map(|i| (i % 251) as u8).collect();
    std::fs::write(&plain, &content).unwrap();
    let key = encrypt::new_key().unwrap();
    assert!(key.len() >= 43, "{key}");
    encrypt_file(&plain, &dir.join("enc"), &key).unwrap();
    let sealed = std::fs::read(dir.join("enc")).unwrap();
    assert_eq!(decrypt(&sealed, &key).unwrap(), content);
    assert!(decrypt(&sealed, &encrypt::new_key().unwrap()).is_err());
}

fn git(dir: &Path, args: &[&str]) -> String {
    crate::git::run("git", dir, args).unwrap()
}

/// An empty bare repository standing in for GitHub's, and a clone of it, as `repo::ensure` leaves one.
fn remote_and_clone(name: &str) -> (PathBuf, PathBuf) {
    let dir = temp(name);
    let remote = dir.join("remote.git");
    std::fs::create_dir_all(&remote).unwrap();
    git(&remote, &["init", "--quiet", "--bare"]);
    git(
        &dir,
        &["clone", "--quiet", remote.to_str().unwrap(), "clone"],
    );
    (remote, dir.join("clone"))
}

#[test]
fn a_new_month_squashes_the_history_and_force_pushes() {
    let (remote, clone) = remote_and_clone("months");
    let file = clone.parent().unwrap().join("day");
    for day in ["1", "2"] {
        std::fs::write(&file, day).unwrap();
        repo::publish(&clone, "2026-01", &[(&file, PLAIN)]).unwrap();
    }
    assert_eq!(git(&remote, &["rev-list", "--count", "main"]).trim(), "2");
    std::fs::write(&file, "3").unwrap();
    repo::publish(&clone, "2026-02", &[(&file, PLAIN)]).unwrap();
    assert_eq!(
        git(&remote, &["rev-list", "--count", "main"]).trim(),
        "2",
        "the squash and February's backup"
    );
    assert_eq!(
        git(&remote, &["show", &format!("main:2026-01/{PLAIN}")]),
        "2"
    );
    assert_eq!(
        git(&remote, &["show", &format!("main:2026-02/{PLAIN}")]),
        "3"
    );
    assert_eq!(
        repo::earlier_months(&clone, "2026-03").unwrap(),
        ["2026-01", "2026-02"]
    );
}

#[test]
fn a_backup_removes_a_copy_under_a_name_no_longer_written() {
    let (remote, clone) = remote_and_clone("names");
    let file = clone.parent().unwrap().join("day");
    std::fs::write(&file, "1").unwrap();
    repo::publish(&clone, "2026-01", &[(&file, "harness.plain.db")]).unwrap();
    repo::publish(&clone, "2026-01", &[(&file, PLAIN)]).unwrap();
    assert_eq!(
        git(&remote, &["ls-tree", "--name-only", "main:2026-01"]).trim(),
        PLAIN
    );
}

#[test]
fn an_unchanged_backup_makes_no_commit() {
    let (remote, clone) = remote_and_clone("same");
    let file = clone.parent().unwrap().join("day");
    std::fs::write(&file, "1").unwrap();
    repo::publish(&clone, "2026-01", &[(&file, PLAIN)]).unwrap();
    repo::publish(&clone, "2026-01", &[(&file, PLAIN)]).unwrap();
    assert_eq!(git(&remote, &["rev-list", "--count", "main"]).trim(), "1");
}

#[test]
fn the_backup_runs_once_a_night_and_only_when_on() {
    let c = db::open(":memory:").unwrap();
    assert!(
        !claim_night(&c, "2026-01-01", 3).unwrap(),
        "never chosen counts as off"
    );
    disable(&c).unwrap();
    assert!(!claim_night(&c, "2026-01-01", 3).unwrap());
    db::set_setting(&c, ENABLED, "true").unwrap();
    assert!(!claim_night(&c, "2026-01-01", 2).unwrap());
    assert!(claim_night(&c, "2026-01-01", 3).unwrap());
    assert!(!claim_night(&c, "2026-01-01", 3).unwrap());
    assert!(claim_night(&c, "2026-01-02", 3).unwrap());
}

#[test]
fn the_status_shows_the_last_backup_or_its_error() {
    let c = db::open(":memory:").unwrap();
    assert_eq!(
        status(&c).unwrap(),
        Status {
            enabled: None,
            last_at: None,
            error: None,
            running: false
        }
    );
    record(&c, &Err("No network.".into())).unwrap();
    assert_eq!(status(&c).unwrap().error.as_deref(), Some("No network."));
    record(&c, &Ok(())).unwrap();
    let s = status(&c).unwrap();
    assert!(s.last_at.is_some() && s.error.is_none(), "{s:?}");
    disable(&c).unwrap();
    assert_eq!(choice(&c).unwrap(), Some(false));
}

#[test]
fn the_clone_is_added_to_the_system_project_once() {
    let c = db::open(":memory:").unwrap();
    let clone = Path::new("/data/harness-db-backup");
    add_to_system(&c, clone).unwrap();
    add_to_system(&c, clone).unwrap();
    let system = db::system_project(&c).unwrap();
    let n: i64 = c
        .query_row(
            "SELECT COUNT(*) FROM project_contexts WHERE project_id = ?1 AND path = ?2",
            [&system.id, "/data/harness-db-backup"],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(n, 1);
}
