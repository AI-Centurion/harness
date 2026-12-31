import { useEffect, useState } from "react";
import { invoke } from "../transport";
import { MODELS, type AccountKind } from "../util";

// What the agent beside the menu is: its pane (null once it has ended), whether it runs on GitHub, and the account
// kind it runs on.
type ModelMenuAgent = { pane?: string | null; onGitHub?: boolean; accountKind: AccountKind };

// The model a full id such as claude-opus-4-1, or an alias such as opus, belongs to; null for one not in MODELS.
export const modelFamily = (model: string) => MODELS.find((m) => model === m || model.includes(`-${m}`)) ?? null;

// A model as the pane shows it: claude-opus-4-1 as opus-4-1.
export const modelLabel = (model: string) => model.replace(/^claude-/, "");

// Why the agent's model cannot be switched from its pane; null when it can (set_agent_model in terminals.rs).
export function modelLockedReason({ pane, onGitHub, accountKind }: ModelMenuAgent) {
  if (!pane) return "This agent has ended.";
  if (accountKind === "deepseek") return "It runs on DeepSeek, which has one model.";
  if (onGitHub) return "It runs on GitHub, which keeps its model until its next start.";
  if (!pane.startsWith("json:")) return "In its terminal, type /model.";
  return null;
}

// The model beside an agent's name, as a menu of MODELS that switches the agent's model. `model` comes from the
// transcript or the item and lags behind a switch, so the picked model shows until it changes; a failed switch goes
// back and is reported with `onError`.
export function ModelMenu({ model, agent, onError }: { model: string | null | undefined; agent: ModelMenuAgent; onError: (message: string) => void }) {
  const [picked, setPicked] = useState<string | null>(null);
  useEffect(() => setPicked(null), [model]);
  const shown = picked ?? model ?? null;
  const family = shown && modelFamily(shown);
  const locked = modelLockedReason(agent);
  if (!shown && locked) return null;
  const pick = (next: string) => {
    const before = picked;
    setPicked(next);
    invoke("set_agent_model", { pane: agent.pane, model: next }).catch((e) => {
      setPicked(before);
      onError(`Model not changed: ${String(e)}`);
    });
  };
  return (
    <select className="log-model-menu" aria-label="Model" title={locked ?? "Switch the agent's model"} disabled={!!locked} value={family ?? ""} onChange={(e) => pick(e.target.value)}>
      {!family && <option value="">{shown ? modelLabel(shown) : "Model"}</option>}
      {MODELS.map((m) => (
        <option key={m} value={m}>
          {m === family && shown ? modelLabel(shown) : m}
        </option>
      ))}
    </select>
  );
}
