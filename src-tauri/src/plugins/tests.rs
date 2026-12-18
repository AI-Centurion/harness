use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use super::{dir, settings_for, SKILLS};
use crate::db;

/// A new empty folder under the system's temporary folder.
fn temp(label: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let d = std::env::temp_dir().join(format!(
        "harness-plugins-{label}-{}-{nanos}",
        std::process::id()
    ));
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn repo_skills() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("skills")
}

#[test]
fn the_repositorys_skills_folder_is_the_harness_plugin() {
    let manifest: Value = serde_json::from_str(
        &std::fs::read_to_string(repo_skills().join(".claude-plugin/plugin.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(manifest["name"], "harness");
}

#[test]
fn skills_names_every_skill_in_the_plugin() {
    let mut found: Vec<String> = std::fs::read_dir(repo_skills())
        .unwrap()
        .flatten()
        .filter(|e| e.path().join("SKILL.md").is_file())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    found.sort();
    let mut listed: Vec<&str> = SKILLS.to_vec();
    listed.sort();
    assert_eq!(found, listed);
}

#[test]
fn the_plugin_is_the_bundled_copy_when_the_app_has_one() {
    let resources = temp("bundled");
    let bundled = resources.join("skills");
    std::fs::create_dir_all(bundled.join(".claude-plugin")).unwrap();
    std::fs::write(
        bundled.join(".claude-plugin/plugin.json"),
        r#"{"name":"harness"}"#,
    )
    .unwrap();
    assert_eq!(dir(Some(&resources)), bundled);
}

#[test]
fn the_plugin_is_the_repositorys_copy_when_none_is_bundled() {
    assert_eq!(dir(Some(&temp("unbundled"))), repo_skills());
    assert_eq!(dir(None), repo_skills());
}

#[test]
fn settings_turn_off_the_users_skills_named_as_harnesss_and_the_plugins_the_persona_may_not_load() {
    let home = temp("home");
    std::fs::create_dir_all(home.join(".claude/plugins")).unwrap();
    let installed = json!({ "plugins": { "slow@market": [{ "scope": "user" }] } });
    std::fs::write(
        home.join(".claude/plugins/installed_plugins.json"),
        installed.to_string(),
    )
    .unwrap();
    let c = db::open(":memory:").unwrap();
    let s = settings_for(&c, &home, "").unwrap();
    assert_eq!(
        s,
        json!({ "enabledPlugins": { "slow@market": false }, "skillOverrides": { "deklonk": "off" } })
    );
}
