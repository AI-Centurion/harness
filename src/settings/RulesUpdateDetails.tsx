import { useEffect, useState } from "react";
import { invoke } from "../transport";
import { type RulesUpdate } from "./types";
import { ConfirmRow } from "./window/ConfirmRow";

// The last merge of new default rules into the user's rules (rules/update.rs): the default's rules that came in, the
// user's kept over the default's, and a button that puts back the rules from before it. Nothing once it is restored.
// `open` shows it unfolded; `onRestored` gets the rules put back.
export function RulesUpdateDetails({ open, onRestored }: { open: boolean; onRestored: (rules: string) => void }) {
  const [update, setUpdate] = useState<RulesUpdate | null>(null);
  const [confirming, setConfirming] = useState(false);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => void invoke<RulesUpdate | null>("rules_last_update").then(setUpdate, (e) => setError(String(e))), []);

  async function restore() {
    setConfirming(false);
    try {
      onRestored(await invoke<string>("restore_rules_before_update"));
      setUpdate(null);
    } catch (e) {
      setError(String(e));
    }
  }

  if (!update) return error ? <p className="error">{error}</p> : null;
  const { incoming_rules: incoming, kept_rules: kept } = update;
  return (
    <details className="rules-update" open={open}>
      <summary>Last update: {count(incoming.length, "rule")} came in, {count(kept.length, "rule")} of yours kept</summary>
      {incoming.length > 0 && <IncomingRuleList rules={incoming} />}
      {kept.length > 0 && <KeptRuleList rules={kept} />}
      {confirming ? (
        <ConfirmRow question="Put back your rules from before this update?" action="Restore" onYes={() => void restore()} onCancel={() => setConfirming(false)} />
      ) : (
        <button type="button" className="close" onClick={() => setConfirming(true)}>
          Restore previous rules
        </button>
      )}
      {error && <p className="error">{error}</p>}
    </details>
  );
}

// The default's rules that came in with the update.
function IncomingRuleList({ rules }: { rules: RulesUpdate["incoming_rules"] }) {
  return (
    <section aria-label="Came in">
      <h5>Came in</h5>
      <ul>{rules.map((rule, i) => <li key={i}>{withoutListMarker(rule)}</li>)}</ul>
    </section>
  );
}

// The user's rules kept over the default's, each with the default's version below it.
function KeptRuleList({ rules }: { rules: RulesUpdate["kept_rules"] }) {
  return (
    <section aria-label="Yours, kept">
      <h5>Yours, kept</h5>
      <ul>
        {rules.map((k, i) => (
          <li key={i}>
            {k.yours === null ? <em>Removed</em> : withoutListMarker(k.yours)}
            <small>Default: {k.default === null ? <em>removed</em> : withoutListMarker(k.default)}</small>
          </li>
        ))}
      </ul>
    </section>
  );
}

const count = (n: number, noun: string) => `${n} ${noun}${n === 1 ? "" : "s"}`;

// A rule as a line of the list it is shown in: without its own `- ` or `1. `.
const withoutListMarker = (rule: string) => rule.replace(/^(?:[-*+]|\d+[.)]) /, "");
