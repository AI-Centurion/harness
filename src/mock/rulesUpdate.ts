// The rules update (rules.rs): with `?rulesUpdate` Harness has just merged new default Rules for agents into the
// user's rules, so the sidebar shows its notice and Settings shows the update, until its rules are restored.
import type { RulesUpdate } from "../settings/types";

export const RULES_BEFORE_UPDATE = "# How to work in this project\n\n- Never push to main.\n- Link every URL.\n- Keep every token in the macOS keychain.";
export const RULES_AFTER_UPDATE = "# How to work in this project\n\n- Never push to main.\n- Merge the base branch before you report.\n- Keep every token in the macOS keychain.";

const SAMPLE_UPDATE: RulesUpdate = {
  incoming_rules: ["- Merge the base branch before you report."],
  kept_rules: [
    { yours: "- Never push to main.", default: "- Never commit or push to the default branch." },
    { yours: null, default: "- Write every URL as a markdown link that says what it is." },
  ],
  replaced_rules: RULES_BEFORE_UPDATE,
  seen: false,
};

// The update's commands; `setRules` changes the rules Settings shows, as a restore does.
export function rulesUpdateAnswers(updated: boolean, setRules: (rules: string) => void) {
  let update: RulesUpdate | null = updated ? { ...SAMPLE_UPDATE } : null;
  if (updated) setRules(RULES_AFTER_UPDATE);
  return {
    rules_last_update: () => update,
    mark_rules_update_seen: () => void (update = update && { ...update, seen: true }),
    restore_rules_before_update: () => {
      if (!update) throw "There is no rules update to undo.";
      const rules = update.replaced_rules;
      update = null;
      setRules(rules);
      return rules;
    },
  };
}
