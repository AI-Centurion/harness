//! What a new worker's prompt size counts.

use super::*;

#[test]
fn file_sources_count_each_file_once_and_name_it_by_its_folder() {
    let root = std::env::temp_dir().join(format!("harness-prompt-size-{}", std::process::id()));
    let (home, app, web) = (root.join("home"), root.join("home/code/app"), root.join("home/code/web"));
    for d in [home.join(".claude/rules"), app.join(".claude/rules"), web.join("src")] {
        std::fs::create_dir_all(&d).unwrap();
    }
    for (p, t) in [
        (home.join(".claude/CLAUDE.md"), "mine\n"),
        (home.join(".claude/rules/style.md"), "style\n"),
        (home.join("code/CLAUDE.md"), "shared\n"),
        (app.join("CLAUDE.md"), "app\n"),
        (app.join(".claude/rules/tests.md"), "tests\n"),
        (web.join("CLAUDE.md"), "web\none\ntwo\n"),
        (web.join("src/CLAUDE.md"), "subfolder\n"),
        (web.join("CLAUDE.local.md"), "  \n"),
    ] {
        std::fs::write(p, t).unwrap();
    }
    let folders = [app, web].map(|f| f.to_string_lossy().into_owned());
    let files = file_sources(&home, &folders);
    let _ = std::fs::remove_dir_all(&root);
    let names: Vec<&str> = files.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names, ["~/.claude/CLAUDE.md", "~/.claude/rules/style.md", "~/code/CLAUDE.md", "app/CLAUDE.md", "app/.claude/rules/tests.md", "web/CLAUDE.md", "web/CLAUDE.local.md"]);
}

#[test]
fn sources_leave_out_empty_ones_count_characters_and_put_the_largest_first() {
    let text = |name: &str, text: &str| SourceText { name: name.into(), text: text.into() };
    let texts = [text("Production rules", ""), text("Worker instructions", "\n\nön\ntwo\n\n"), text("web/CLAUDE.md", "a\nb\nc\nd\n"), text("web/CLAUDE.local.md", "  \n")];
    assert_eq!(sources(&texts), [
        PromptSource { name: "web/CLAUDE.md".into(), characters: 7, lines: 4 },
        PromptSource { name: "Worker instructions".into(), characters: 6, lines: 2 },
    ]);
}

#[test]
fn worker_sections_match_what_a_worker_is_started_with() {
    let sections = worker_sections("agent-name", None);
    assert!(sections.iter().any(|s| s == WORKER_RULES));
    assert!(sections.contains(&crate::names::rule("agent-name")));
}

#[test]
fn a_rules_file_holds_its_parts_in_order_without_the_empty_ones() {
    let parts = source_texts([
        ("Harness commands", "commands\n".into()),
        ("Rules from Settings", "  settings\n".into()),
        ("Project instructions", String::new()),
        ("Production rules", "\nproduction\n".into()),
        ("Worker instructions", "own".into()),
    ]);
    assert_eq!(rules_text(&parts), "commands\n\nsettings\n\nproduction\n\nown\n");
}
