//! The rules tool: the user's choice in the conversation about a new default of the rules (rules.rs).

use super::*;

pub(super) async fn choose_rules(app: &AppHandle, args: &Value) -> Result<String, String> {
    let choice = args["choice"].as_str().filter(|c| RULES_CHOICES.contains(c)).ok_or(format!("choice must be one of {}.", RULES_CHOICES.join(", ")))?;
    let rules = match args.get("rules") {
        Some(Value::String(_)) => Some(text(args, "rules", MAX_TEXT)?),
        _ => None,
    };
    let reply = command(app, "choose_rules", json!({ "choice": choice, "rules": rules })).await?;
    Ok(reply.as_str().unwrap_or_default().to_string())
}
