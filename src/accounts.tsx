import { useEffect, useRef, useState, type FormEvent } from "react";
import { invoke, isRemote } from "./transport";
import { PauseIcon, PlayIcon } from "./icons";
import type { Settings } from "./settings";
import type { Account, AccountKind } from "./util";

const DEEPSEEK_NOTE =
  "Runs queue workers only, on DeepSeek's models. Automatic never picks it, and its model cannot read images. " +
  "In a project set to it, triage, review and conversations run on Main login.";

// A saved account's line: its name, then what Automatic does with it.
function AccountName({ account, paused }: { account: Account; paused: boolean }) {
  return (
    <span>
      {account.name}
      {account.kind === "deepseek" && <span className="muted"> (DeepSeek: queue workers only)</span>}
      {paused && <span className="muted"> (paused: Automatic skips it)</span>}
    </span>
  );
}

// Saved at once, not with Settings' Save. The token or API key goes from the password box to the Keychain and is
// never kept in React state; only names and kinds come back.
function ClaudeAccounts() {
  const [accounts, setAccounts] = useState<Account[]>([]);
  const [name, setName] = useState("");
  const [kind, setKind] = useState<AccountKind>("claude");
  const token = useRef<HTMLInputElement>(null);
  const [confirming, setConfirming] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const [automatic, setAutomatic] = useState<boolean | null>(null);
  const [paused, setPaused] = useState<string[]>([]);
  const reload = () =>
    Promise.all([invoke<Account[]>("list_claude_accounts"), invoke<string[]>("list_paused_claude_accounts")]).then(
      ([a, p]) => {
        setAccounts(a);
        setPaused(p);
      },
      (e) => setError(String(e)),
    );
  useEffect(() => void reload(), []);
  useEffect(() => void invoke<Settings>("get_settings").then((s) => setAutomatic(s.automatic), (e) => setError(String(e))), []);

  const automaticSwitch = (
    <>
      <div className="settings-row">
        <label>
          <input
            type="checkbox"
            aria-describedby="automatic-help"
            disabled={automatic === null || busy}
            checked={automatic ?? true}
            onChange={(e) => {
              const on = e.target.checked;
              run(() => invoke("set_automatic", { on }).then(() => setAutomatic(on)));
            }}
          />{" "}
          Automatic
        </label>
      </div>
      <p id="automatic-help" className="muted">
        Projects run on Main login, then move to the next account below when one reaches its usage limit, and back once
        it has usage again. A project's settings or its menu can turn this on or off for that project alone.
      </p>
    </>
  );

  async function run(call: () => Promise<unknown>) {
    setBusy(true);
    setError(null);
    try {
      await call();
      await reload();
    } catch (e) {
      setError(String(e));
    }
    setBusy(false);
  }

  function add(e: FormEvent) {
    e.preventDefault();
    // The box is in the form that was submitted, so it is there.
    const box = token.current!;
    run(async () => {
      await invoke("add_claude_account", { name, kind, token: box.value });
      box.value = "";
      setName("");
    });
  }

  if (isRemote)
    return (
      <div className="accounts">
        <h3>Accounts</h3>
        {automaticSwitch}
        <ul className="list accounts-list">
          <li className="settings-row">
            <span>Main login (the account signed in on this Mac)</span>
          </li>
          {accounts.map((a) => (
            <li key={a.name} className="settings-row">
              <AccountName account={a} paused={paused.includes(a.name)} />
            </li>
          ))}
        </ul>
        {error && <p className="error">{error}</p>}
        <p className="muted">For security reasons, you can only add or remove accounts in Harness on your Mac.</p>
      </div>
    );

  return (
    <div className="accounts">
      <h3>Accounts</h3>
      {automaticSwitch}
      <p className="muted">With Automatic off, a project's sessions run on the account chosen in its settings.</p>
      <details className="muted">
        <summary>How to add another Claude account (Pro, Max, Team or Enterprise)</summary>
        <ol>
          <li>In your web browser, sign in to claude.ai with that account.</li>
          <li>
            In Terminal, run <code>claude setup-token</code>. It opens the browser: approve access there with that account.
          </li>
          <li>Copy the token it prints and paste it below with a short name.</li>
        </ol>
        <p>
          The token lasts one year and is stored only in this Mac's Keychain. The account signed in on this Mac stays as it
          is. Sessions on an added account cannot use Remote Control or the claude.ai connectors.
        </p>
      </details>
      <ul className="list accounts-list">
        <li className="settings-row">
          <span>Main login (the account signed in on this Mac)</span>
        </li>
        {accounts.map(({ name: n, kind: k }) => (
          <li key={n} className="settings-row">
            {confirming === n ? (
              <>
                <span>
                  Remove {n} and delete its {k === "deepseek" ? "API key" : "token"} from the Keychain?
                </span>
                <span className="accounts-confirm">
                  <button className="close" disabled={busy} onClick={() => run(() => invoke("remove_claude_account", { name: n }))}>
                    Remove
                  </button>
                  <button className="close" autoFocus disabled={busy} onClick={() => setConfirming(null)}>
                    Cancel
                  </button>
                </span>
              </>
            ) : (
              <>
                <AccountName account={{ name: n, kind: k }} paused={paused.includes(n)} />
                <span className="accounts-confirm">
                  {k === "claude" && (
                    <button
                      className="close"
                      aria-label={`${paused.includes(n) ? "Resume" : "Pause"} ${n}`}
                      title={`${paused.includes(n) ? "Resume" : "Pause"} ${n}`}
                      disabled={busy}
                      onClick={() => run(() => invoke("set_claude_account_paused", { name: n, paused: !paused.includes(n) }))}
                    >
                      {paused.includes(n) ? <PlayIcon /> : <PauseIcon />}
                    </button>
                  )}
                  <button className="close" aria-label={`Remove ${n}`} onClick={() => setConfirming(n)}>
                    Remove
                  </button>
                </span>
              </>
            )}
          </li>
        ))}
      </ul>
      <form className="settings-row accounts-form" onSubmit={add}>
        <select aria-label="Account kind" value={kind} disabled={busy} onChange={(e) => setKind(e.target.value as AccountKind)}>
          <option value="claude">Claude</option>
          <option value="deepseek">DeepSeek</option>
        </select>
        <input aria-label="Account name" placeholder="Name" maxLength={32} value={name} onChange={(e) => setName(e.target.value)} />
        <input
          ref={token}
          type="password"
          aria-label={kind === "deepseek" ? "API key" : "Token"}
          placeholder={kind === "deepseek" ? "API key" : "Token"}
          autoComplete="off"
          spellCheck={false}
        />
        <button className="close" type="submit" disabled={busy || !name.trim()}>
          Add account
        </button>
      </form>
      {kind === "deepseek" && <p className="muted">{DEEPSEEK_NOTE}</p>}
      {error && <p className="error">{error}</p>}
    </div>
  );
}

export { ClaudeAccounts };
