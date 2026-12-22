use super::*;

fn named(name: &str, body: &str) -> Persona {
    Persona {
        name: name.into(),
        description: "d".into(),
        model: String::new(),
        tools: String::new(),
        body: body.into(),
        role: String::new(),
    }
}

/// `tools`, then every Harness tool, as `agents_json` writes a persona's tool list.
fn with_harness(tools: &[&str]) -> serde_json::Value {
    tools
        .iter()
        .map(|t| t.to_string())
        .chain(crate::tools::names())
        .collect::<Vec<_>>()
        .into()
}

#[test]
fn defaults_parse_and_validate() {
    let all = defaults();
    assert_eq!(
        all.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(),
        [
            "coder",
            "simple-coder",
            "chat",
            "triager",
            "context-mapper",
            "judge",
            "slack-triager",
            "slack-voice",
            "issue-reporter"
        ]
    );
    validate(&all, crate::tmux::MODELS).unwrap();
}

#[test]
fn agents_json_holds_the_issue_reporter_with_no_edit_tools_and_no_other_role() {
    let v: serde_json::Value = serde_json::from_str(&agents_json(&defaults())).unwrap();
    assert!(v.get(JUDGE).is_none());
    assert!(v.get(TRIAGER).is_none());
    let tools = v[ISSUE_REPORTER]["tools"].as_array().unwrap();
    for tool in ["file_issue", "fix_issue"] {
        let name = crate::tools::names()
            .into_iter()
            .find(|n| n.ends_with(&format!("__{tool}")))
            .unwrap();
        assert!(tools.contains(&name.into()), "{tool}");
    }
    for edit in ["Edit", "Write", "Bash", "NotebookEdit"] {
        assert!(!tools.contains(&edit.into()), "{edit}");
    }
}

#[test]
fn agents_json_leaves_out_empty_model_and_tools() {
    let mut p = named("a", "Do it.");
    p.tools = "Bash, Read".into();
    let v: serde_json::Value = serde_json::from_str(&agents_json(&[p, named("b", "x")])).unwrap();
    assert_eq!(
        v["a"],
        serde_json::json!({ "description": "d", "prompt": "Do it.", "tools": with_harness(&["Bash", "Read", "AskUserQuestion", "Skill"]) })
    );
    assert_eq!(
        v["b"],
        serde_json::json!({ "description": "d", "prompt": "x" })
    );
}

#[test]
fn agents_json_does_not_add_ask_user_question_twice() {
    let mut p = named("a", "x");
    p.tools = "Bash, AskUserQuestion".into();
    let v: serde_json::Value = serde_json::from_str(&agents_json(&[p])).unwrap();
    assert_eq!(
        v["a"]["tools"],
        with_harness(&["Bash", "AskUserQuestion", "Skill"])
    );
}

#[test]
fn agents_json_gives_a_tool_list_the_harness_tools_once() {
    let mut p = named("a", "x");
    p.tools = "Bash, mcp__harness__answer_task_questions".into();
    let v: serde_json::Value = serde_json::from_str(&agents_json(&[p])).unwrap();
    let tools = v["a"]["tools"].as_array().unwrap();
    assert_eq!(
        tools
            .iter()
            .filter(|t| *t == "mcp__harness__answer_task_questions")
            .count(),
        1
    );
    assert!(tools.iter().any(|t| t == "mcp__harness__archive_project"));
}

#[test]
fn agents_json_does_not_add_skill_twice() {
    let mut p = named("a", "x");
    p.tools = "Bash, Skill".into();
    let v: serde_json::Value = serde_json::from_str(&agents_json(&[p])).unwrap();
    assert_eq!(
        v["a"]["tools"],
        with_harness(&["Bash", "Skill", "AskUserQuestion"])
    );
}

#[test]
fn first_load_seeds_the_defaults_with_their_bases() {
    let s = reconcile(&[named("a", "1")], None);
    assert_eq!(s.personas, [named("a", "1")]);
    assert_eq!(s.bases["a"], named("a", "1"));
}

#[test]
fn an_update_replaces_unchanged_copies_and_waits_on_changed_ones() {
    let old = reconcile(&[named("a", "1"), named("b", "1")], None);
    let mut mine = old.clone();
    mine.personas[1].body = "mine".into();
    let s = reconcile(&[named("a", "2"), named("b", "2")], Some(mine));
    assert_eq!(s.personas, [named("a", "2"), named("b", "mine")]);
    assert_eq!(s.bases["a"], named("a", "2"));
    assert_eq!(s.bases["b"], named("b", "1"));
    assert_eq!(s.newer.keys().collect::<Vec<_>>(), ["b"]);
    // The same version again changes nothing.
    assert_eq!(
        reconcile(&[named("a", "2"), named("b", "2")], Some(s.clone())),
        s
    );
}

#[test]
fn a_deleted_default_stays_deleted_and_a_new_one_is_added() {
    let mut s = reconcile(&[named("a", "1"), named("b", "1")], None);
    s.personas.remove(0);
    let s = reconcile(
        &[named("a", "2"), named("b", "1"), named("c", "1")],
        Some(s),
    );
    assert_eq!(s.personas, [named("b", "1"), named("c", "1")]);
    assert!(s.newer.is_empty());
    assert_eq!(s.bases["c"], named("c", "1"));
}

#[test]
fn a_copy_edited_to_match_the_new_default_takes_it_as_its_base() {
    let mut s = reconcile(&[named("a", "1")], None);
    s.personas[0].body = "2".into();
    let s = reconcile(&[named("a", "2")], Some(s));
    assert!(s.newer.is_empty());
    assert_eq!(s.bases["a"], named("a", "2"));
}

#[test]
fn retired_defaults_go_unless_the_user_changed_them() {
    let mut s = reconcile(
        &[
            named("researcher", "1"),
            named("actor", "1"),
            named("chat", "1"),
        ],
        None,
    );
    s.personas[1].body = "mine".into();
    s.newer.insert("actor".into(), named("actor", "2"));
    let s = reconcile(&[named("chat", "1")], Some(s));
    assert_eq!(s.personas, [named("actor", "mine"), named("chat", "1")]);
    assert_eq!(s.bases.keys().collect::<Vec<_>>(), ["chat"]);
    assert!(s.newer.is_empty());
}

#[test]
fn the_persona_of_an_agent_harness_no_longer_has_goes_even_when_changed() {
    let gone = Persona {
        role: "assistant".into(),
        ..named("assistant", "1")
    };
    let mut s = reconcile(&[gone.clone(), named("chat", "1")], None);
    s.personas[0].body = "mine".into();
    s.newer.insert("assistant".into(), gone);
    assert_eq!(
        reconcile(&[named("chat", "1")], Some(s)),
        reconcile(&[named("chat", "1")], None)
    );
}
