import { useState } from "react";
import { MAIN } from "../../accountNames";
import { HelpTip } from "../../HelpTip";
import { HELP_LINKS } from "../../helpLinks";
import { isRemote } from "../../transport";
import { SettingsCard } from "../window/SettingsCard";
import { SettingsRow } from "../window/SettingsRow";
import { AccountOptions } from "./AccountOptions";
import { AccountRow, noteOf } from "./AccountRow";
import { AddAccount } from "./AddAccount";
import { SwitchAt } from "./SwitchAt";
import { useClaudeAccounts } from "./useClaudeAccounts";

// The Claude and DeepSeek accounts agents run on. They are added, changed and removed on the Mac only; the phone shows
// them. `showCount` gets how many there are, the main login included.
export function AccountsPage({ showCount }: { showCount: (count: number) => void }) {
  const claude = useClaudeAccounts(showCount);
  const { accounts, paused, thresholdOf, busy, error, run } = claude;
  const [adding, setAdding] = useState(false);
  return (
    <>
      <SettingsCard
        icon="person"
        tone="agent-say"
        title="Claude accounts"
        help={
          <HelpTip about="Claude accounts" links={[HELP_LINKS.usageLimits]}>
            <p>Harness keeps the token or API key of each account you add in this Mac's Keychain.</p>
            <p>"Switch at" is the share of the five-hour or weekly usage at which projects move to the next account.</p>
          </HelpTip>
        }
        end={
          !isRemote && (
            <button className="close" data-primary disabled={adding} onClick={() => setAdding(true)}>
              Add account
            </button>
          )
        }
      >
        {adding && <AddAccount busy={busy} run={run} close={() => setAdding(false)} />}
        <SettingsRow icon="person" name="Main login" note={isRemote ? "Signed in on your Mac" : "Signed in on this Mac"}>
          {!isRemote && <SwitchAt name={MAIN} label="Main login" percent={thresholdOf(MAIN)} busy={busy} run={run} />}
        </SettingsRow>
        {accounts.map((a) =>
          isRemote ? (
            <SettingsRow key={a.name} icon="person" name={a.name} note={noteOf(a, paused.includes(a.name))} />
          ) : (
            <AccountRow key={a.name} account={a} paused={paused.includes(a.name)} threshold={thresholdOf(a.name)} busy={busy} run={run} />
          ),
        )}
        {error && <p className="error">{error}</p>}
      </SettingsCard>
      {isRemote && <p className="settings-note">Add, change or remove accounts in Harness on your Mac.</p>}
      <AccountOptions claude={claude} />
    </>
  );
}
