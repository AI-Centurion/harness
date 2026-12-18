//! The triager's rules, and when it moves on to another model.

use super::*;

#[test]
fn only_a_production_triager_is_told_to_end_the_brief_with_a_deklonk_step() {
    let coder = crate::personas::Persona {
        name: "coder".into(),
        description: "Writes\ncode".into(),
        model: String::new(),
        tools: String::new(),
        body: String::new(),
        role: String::new(),
    };
    let fable = crate::personas::Persona {
        name: "fast".into(),
        model: "fable".into(),
        ..coder.clone()
    };
    let personas = [&coder, &fable];
    let prototype = triage_rules("You triage.", &personas, "", false);
    assert_eq!(prototype, "You triage.\n\nPersonas (name, own model, what it is for):\n- coder (the session's): Writes code\n- fast (fable): Writes code\n");
    let production = triage_rules("You triage.", &personas, "## Folders\n", true);
    assert!(
        production.starts_with(&format!(
            "{prototype}\n## Folders\n\n## Production quality\n"
        )),
        "{production}"
    );
    for rule in [
        "`- [ ] Run /harness:deklonk on the files this changed`",
        "`- Run /harness:deklonk on the files this changed`",
        "itself a /harness:deklonk run or a clean-up",
    ] {
        assert!(production.contains(rule), "{rule}");
        assert!(!prototype.contains(rule), "{rule}");
    }
}

#[test]
fn moves_on_only_when_the_model_cannot_be_used() {
    assert!(model_unavailable("The triager failed: You're out of usage credits. Switch to another model, or manage usage credits at https://claude.ai/settings/usage?from=cc_cli_limit_message, to continue."));
    assert!(model_unavailable(
        "The triager stopped: [claude-code:unrecognized_model] {\"model\":\"fable\"}"
    ));
    assert!(!model_unavailable(
        "The triager failed: it returned no brief"
    ));
    assert!(!model_unavailable("The triager stopped: it gave no answer"));
}
