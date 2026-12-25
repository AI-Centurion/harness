//! The triager's rules, and when it moves on to another model.

use super::*;

#[test]
fn only_a_production_triager_is_told_to_end_the_brief_with_a_deklonk_step() {
    let coder = crate::personas::Persona { name: "coder".into(), description: "Writes\ncode".into(), model: String::new(), tools: String::new(), body: String::new(), role: String::new() };
    let fable = crate::personas::Persona { name: "fast".into(), model: "fable".into(), ..coder.clone() };
    let personas = [&coder, &fable];
    let prototype = triage_rules("You triage.", &personas, "", false);
    assert_eq!(prototype, "You triage.\n\nPersonas (name, own model, what it is for):\n- coder (the session's): Writes code\n- fast (fable): Writes code\n");
    let production = triage_rules("You triage.", &personas, "## Folders\n", true);
    assert!(production.starts_with(&format!("{prototype}\n## Folders\n\n## Production quality\n")), "{production}");
    for rule in ["`- [ ] Run /harness:deklonk on the files this changed`", "`- Run /harness:deklonk on the files this changed`", "itself a /harness:deklonk run or a clean-up"] {
        assert!(production.contains(rule), "{rule}");
        assert!(!prototype.contains(rule), "{rule}");
    }
}

#[test]
fn moves_on_only_when_the_model_cannot_be_used() {
    assert!(model_unavailable("The triager failed: You're out of usage credits. Switch to another model, or manage usage credits at https://claude.ai/settings/usage?from=cc_cli_limit_message, to continue."));
    assert!(model_unavailable("The triager stopped: [claude-code:unrecognized_model] {\"model\":\"fable\"}"));
    assert!(!model_unavailable("The triager failed: it returned no brief"));
    assert!(!model_unavailable("The triager stopped: it gave no answer"));
}

#[test]
fn a_triagers_failure_is_saved_again_until_it_works_or_the_tries_run_out() {
    let run = |works_at: u32| {
        let (tries, pauses) = (std::cell::Cell::new(0), std::cell::Cell::new(0));
        let save = || {
            tries.set(tries.get() + 1);
            if tries.get() == works_at { Ok(()) } else { Err(format!("try {}", tries.get())) }
        };
        let saved = crate::queue::triage::save_failure(save, |_| pauses.set(pauses.get() + 1));
        (saved, tries.get(), pauses.get())
    };
    assert_eq!(run(1), (Ok(()), 1, 0));
    assert_eq!(run(3), (Ok(()), 3, 2));
    assert_eq!(run(10), (Ok(()), 10, 9));
    assert_eq!(run(99), (Err("try 10".into()), 10, 9));
}
