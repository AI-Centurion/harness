import { useState } from "react";
import { invoke } from "../../transport";
import type { Account } from "../../util";
import { ConfirmRow } from "../window/ConfirmRow";
import { SettingsIcon } from "../window/SettingsIcon";
import { SettingsRow } from "../window/SettingsRow";
import { SwitchAt } from "./SwitchAt";
import { type RunAccountCall } from "./useClaudeAccounts";

export const noteOf = (account: Account, paused: boolean) =>
  `${account.kind === "deepseek" ? "DeepSeek" : "Claude"}${paused ? ", paused: skipped when switching" : ""}`;

// One saved account on the Mac: its name, its switch threshold if it is a Claude account (DeepSeek reports no usage),
// Pause for automatic switching, and Remove, which asks first.
export function AccountRow(props: { account: Account; paused: boolean; threshold: number; busy: boolean; run: RunAccountCall }) {
  const { account, paused, threshold, busy, run } = props;
  const { name, kind } = account;
  const [removing, setRemoving] = useState(false);
  if (removing)
    return (
      <ConfirmRow
        question={`Remove ${name} and delete its ${kind === "deepseek" ? "API key" : "token"} from the Keychain?`}
        action="Remove"
        busy={busy}
        onYes={() => void run(() => invoke("remove_claude_account", { name })).then((removed) => !removed && setRemoving(false))}
        onCancel={() => setRemoving(false)}
      />
    );
  const pauseLabel = `${paused ? "Resume" : "Pause"} ${name}`;
  const removeLabel = `Remove ${name}`;
  return (
    <SettingsRow icon="person" name={name} note={noteOf(account, paused)}>
      {kind === "claude" && <SwitchAt name={name} label={name} percent={threshold} busy={busy} run={run} />}
      <button
        className="settings-icon-button"
        aria-label={pauseLabel}
        title={pauseLabel}
        disabled={busy}
        onClick={() => void run(() => invoke("set_claude_account_paused", { name, paused: !paused }))}
      >
        <SettingsIcon name={paused ? "play" : "pause"} />
      </button>
      <button className="settings-icon-button" aria-label={removeLabel} title={removeLabel} disabled={busy} onClick={() => setRemoving(true)}>
        <SettingsIcon name="trash" />
      </button>
    </SettingsRow>
  );
}
