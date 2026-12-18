//! The triager's rules: the project's personas, contexts and production rules.

use super::*;

/// What a triager in Production mode is told on top of its persona: end each brief with a `/harness:deklonk` step.
pub(super) const PRODUCTION_TRIAGE: &str =
    prompts::text(include_str!("../../../prompts/production-triage.md"));

/// The triager's system prompt: its persona's instructions `body`, the `personas` a worker can run as, the project's
/// `contexts` (`context_map::section`, empty for none) and, for a project in Production mode, `PRODUCTION_TRIAGE`.
pub(super) fn triage_rules(
    body: &str,
    personas: &[&personas::Persona],
    contexts: &str,
    production: bool,
) -> String {
    let mut rules = format!("{body}\n\nPersonas (name, own model, what it is for):\n");
    for p in personas {
        let model = if p.model.is_empty() {
            "the session's"
        } else {
            p.model.as_str()
        };
        rules.push_str(&format!(
            "- {} ({model}): {}\n",
            p.name,
            p.description.replace('\n', " ")
        ));
    }
    if !contexts.is_empty() {
        rules.push_str(&format!("\n{contexts}"));
    }
    if production {
        rules.push_str(&format!("\n{PRODUCTION_TRIAGE}\n"));
    }
    rules
}
