import { useState } from "react";
import { invoke } from "../../transport";
import { type RunAccountCall } from "./useClaudeAccounts";

// The percent of a usage window at which Automatic moves on from Claude account `name`, saved on blur or Enter.
export function SwitchAt({ name, label, percent, busy, run }: { name: string; label: string; percent: number; busy: boolean; run: RunAccountCall }) {
  const [draft, setDraft] = useState(String(percent));
  // A new saved percent replaces the draft in the same render, so no late effect can overwrite what is being typed.
  const [shown, setShown] = useState(percent);
  if (percent !== shown) {
    setShown(percent);
    setDraft(String(percent));
  }
  function save() {
    const value = Math.min(100, Math.max(1, Number(draft)));
    const changed = draft.trim() !== "" && !Number.isNaN(value) && value !== percent;
    setDraft(String(changed ? value : percent));
    if (changed) void run(() => invoke("set_claude_account_threshold", { name, percent: value }));
  }
  return (
    <label className="settings-hint settings-percent" title="Projects move to the next account once this much of a usage window is used">
      Switch at
      <input
        type="number"
        min={1}
        max={100}
        aria-label={`Switch threshold of ${label}, in percent`}
        disabled={busy}
        value={draft}
        onChange={(e) => setDraft(e.target.value)}
        onBlur={save}
        onKeyDown={(e) => e.key === "Enter" && e.currentTarget.blur()}
      />
      %
    </label>
  );
}
