import { useRef, useState, type FormEvent } from "react";
import { HelpTip } from "../../HelpTip";
import { HELP_LINKS } from "../../helpLinks";
import { invoke } from "../../transport";
import type { AccountKind } from "../../util";
import { SettingsCardBody } from "../window/SettingsCard";
import { SettingsField } from "../window/SettingsField";
import { type RunAccountCall } from "./useClaudeAccounts";

// Adds a Claude account with its token or a DeepSeek one with its API key. The secret goes from the password box to
// the Keychain and is never kept in React state.
export function AddAccount({ busy, run, close }: { busy: boolean; run: RunAccountCall; close: () => void }) {
  const [name, setName] = useState("");
  const [kind, setKind] = useState<AccountKind>("claude");
  const secret = useRef<HTMLInputElement>(null);

  async function add(e: FormEvent) {
    e.preventDefault();
    // The box is in the form that was submitted, so it is there.
    const added = await run(() => invoke("add_claude_account", { name, kind, token: secret.current!.value }));
    if (added) close();
  }

  return (
    <SettingsCardBody>
      <form onSubmit={(e) => void add(e)}>
        <SettingsField label="Kind">
          <select value={kind} disabled={busy} onChange={(e) => setKind(e.target.value as AccountKind)}>
            <option value="claude">Claude</option>
            <option value="deepseek">DeepSeek</option>
          </select>
        </SettingsField>
        <SettingsField label="Name">
          <input autoComplete="off" autoFocus maxLength={32} value={name} onChange={(e) => setName(e.target.value)} />
        </SettingsField>
        <SettingsField label={kind === "deepseek" ? "API key" : "Token"}>
          <input ref={secret} type="password" autoComplete="off" spellCheck={false} />
        </SettingsField>
        <div className="settings-buttons">
          {kind === "deepseek" ? (
            <HelpTip about="Add a DeepSeek account" links={[HELP_LINKS.deepseek]}>
              Runs on DeepSeek's models. Its main model can't read images, so image attachments are turned off in sessions on it.
            </HelpTip>
          ) : (
            <HelpTip about="Add a Claude account" links={[HELP_LINKS.authentication]}>
              {HOW_TO_ADD}
            </HelpTip>
          )}
          <button type="button" className="close" disabled={busy} onClick={close}>
            Cancel
          </button>
          <button type="submit" className="close" data-primary disabled={busy || !name.trim()}>
            Save account
          </button>
        </div>
      </form>
    </SettingsCardBody>
  );
}

const HOW_TO_ADD = (
  <>
    <p>To add another Claude account (Pro, Max, Team or Enterprise):</p>
    <ol>
      <li>In your web browser, sign in to claude.ai with that account.</li>
      <li>
        In Terminal, run <code>claude setup-token</code>. It opens the browser: approve access there with that account.
      </li>
      <li>Copy the token it prints and paste it here with a short name.</li>
    </ol>
    <p>
      The token lasts one year and is stored only in this Mac's Keychain. The account signed in on this Mac stays as it is. Sessions on an added
      account cannot use Remote Control or the claude.ai connectors, publish artifacts, or load the skills of your claude.ai account; those on the
      main login can.
    </p>
  </>
);
