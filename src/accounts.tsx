import { useEffect, useRef, useState, type FormEvent, type ReactNode } from "react";
import { invoke, isRemote } from "./transport";
import { PauseIcon, PlayIcon } from "./icons";
import type { Settings } from "./settings";
import type { Account, AccountKind } from "./util";
import { HelpTip } from "./HelpTip";
import { HELP_LINKS } from "./helpLinks";
import { MainTokenSetting } from "./settings/MainTokenSetting";

const DEEPSEEK_NOTE =
  "Runs on DeepSeek's models. Its main model can't read images, so image attachments are turned off in sessions on it.";

// A saved account's line: its name, then what Automatic does with it.
function AccountName({ account, paused }: { account: Account; paused: boolean }) {
  return (
    <span>
      {account.name}
      {account.kind === "deepseek" && <span className="muted"> (DeepSeek)</span>}
      {paused && <span className="muted"> (paused: skipped when switching)</span>}
    </span>
  );
}

type Run = (call: () => Promise<unknown>) => Promise<void>;

// The app-wide Automatic box and what it does.
function AutomaticSwitch(props: { automatic: boolean | null; busy: boolean; run: Run; setAutomatic: (on: boolean) => void }) {
  const { automatic, busy, run, setAutomatic } = props;
  return (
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
        Automatically switch to a free account
      </label>
      <HelpTip about="automatic account switching" id="automatic-help" links={[HELP_LINKS.usageLimits]}>
        <p>
          Projects run on Main login, then move to the next account below when one reaches its switch threshold (the
          "Switch at" share of its five-hour or weekly usage), and back once it is below that again.
        </p>
        <p>
          With this off, a project's sessions run on the account chosen in its settings. A project's settings or its
          menu can turn this on or off for that project alone.
        </p>
      </HelpTip>
    </div>
  );
}

// The app-wide Trim prompts box and what it does.
function TrimPromptsSwitch(props: { on: boolean | null; busy: boolean; run: Run; setOn: (on: boolean) => void }) {
  const { on, busy, run, setOn } = props;
  return (
    <div className="settings-row">
      <label>
        <input
          type="checkbox"
          aria-describedby="trim-prompts-help"
          disabled={on === null || busy}
          checked={on ?? true}
          onChange={(e) => {
            const next = e.target.checked;
            run(() => invoke("set_trim_prompts", { on: next }).then(() => setOn(next)));
          }}
        />{" "}
        Trim prompts
      </label>
      <HelpTip about="Trim prompts" id="trim-prompts-help">
        <p>
          Sessions on Claude accounts send their requests through Harness, which cuts what Claude Code adds to each one
          that its agents do not use: the reminders of your email address and of commit attribution, Claude Code's memory
          files, what session-start hooks print, the lists of agent types and skills, and the tools for sub-agents,
          workflows and wake-ups.
        </p>
        <p>
          Switched off, running sessions send their next request whole; sessions started while it is off go straight to
          Anthropic. DeepSeek accounts are never trimmed.
        </p>
      </HelpTip>
    </div>
  );
}

// The row's buttons while Remove waits for a yes.
function ConfirmRemove({ account, busy, run, cancel }: { account: Account; busy: boolean; run: Run; cancel: () => void }) {
  return (
    <>
      <span className="accounts-question">
        Remove {account.name} and delete its {account.kind === "deepseek" ? "API key" : "token"} from the Keychain?
      </span>
      <span className="accounts-confirm">
        <button className="close" disabled={busy} onClick={() => run(() => invoke("remove_claude_account", { name: account.name }))}>
          Remove
        </button>
        <button className="close" autoFocus disabled={busy} onClick={cancel}>
          Cancel
        </button>
      </span>
    </>
  );
}

// Pauses a Claude account for Automatic, or resumes it.
function PauseButton({ name, paused, busy, run }: { name: string; paused: boolean; busy: boolean; run: Run }) {
  const label = `${paused ? "Resume" : "Pause"} ${name}`;
  return (
    <button
      className="close"
      aria-label={label}
      title={label}
      disabled={busy}
      onClick={() => run(() => invoke("set_claude_account_paused", { name, paused: !paused }))}
    >
      {paused ? <PlayIcon /> : <PauseIcon />}
    </button>
  );
}

// The main login's name where the back end expects an account (accounts.rs `MAIN`).
export const MAIN = "@main";
// The switch threshold of an account the back end has not listed yet (accounts.rs `DEFAULT_THRESHOLD`).
const DEFAULT_THRESHOLD = 95;

// The percent of a usage window at which Automatic moves on from Claude account `name`, saved on blur or Enter.
function SwitchAt({ name, label, percent, busy, run }: { name: string; label: string; percent: number; busy: boolean; run: Run }) {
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
    if (changed) run(() => invoke("set_claude_account_threshold", { name, percent: value }));
  }
  return (
    <label className="accounts-threshold" title="Projects move to the next account once this much of a usage window is used">
      Switch at{" "}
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

// One saved account on the Mac: its name, its switch threshold if it is a Claude account (DeepSeek reports no usage),
// a pause button, and Remove, which asks first.
function AccountRow(props: {
  account: Account;
  paused: boolean;
  threshold: number;
  busy: boolean;
  run: Run;
  confirming: boolean;
  setConfirming: (name: string | null) => void;
}) {
  const { account, paused, threshold, busy, run, confirming, setConfirming } = props;
  return (
    <li className="settings-row">
      {confirming ? (
        <ConfirmRemove account={account} busy={busy} run={run} cancel={() => setConfirming(null)} />
      ) : (
        <>
          <AccountName account={account} paused={paused} />
          {account.kind === "claude" && <SwitchAt name={account.name} label={account.name} percent={threshold} busy={busy} run={run} />}
          <span className="accounts-confirm">
            <PauseButton name={account.name} paused={paused} busy={busy} run={run} />
            <button className="close" aria-label={`Remove ${account.name}`} onClick={() => setConfirming(account.name)}>
              Remove
            </button>
          </span>
        </>
      )}
    </li>
  );
}

// Adds a Claude account with its token or a DeepSeek one with its API key. The secret goes from the password box to
// the Keychain and is never kept in React state.
function AddAccount({ busy, run }: { busy: boolean; run: Run }) {
  const [name, setName] = useState("");
  const [kind, setKind] = useState<AccountKind>("claude");
  const token = useRef<HTMLInputElement>(null);
  const secret = kind === "deepseek" ? "API key" : "Token";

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

  return (
    <form className="settings-row accounts-form" onSubmit={add}>
      <select aria-label="Account kind" value={kind} disabled={busy} onChange={(e) => setKind(e.target.value as AccountKind)}>
        <option value="claude">Claude</option>
        <option value="deepseek">DeepSeek</option>
      </select>
      <input aria-label="Account name" placeholder="Name" maxLength={32} value={name} onChange={(e) => setName(e.target.value)} />
      <input ref={token} type="password" aria-label={secret} placeholder={secret} autoComplete="off" spellCheck={false} />
      <button className="close" type="submit" disabled={busy || !name.trim()}>
        Add account
      </button>
      {kind === "deepseek" ? (
        <HelpTip about="Add a DeepSeek account" links={[HELP_LINKS.deepseek]}>
          {DEEPSEEK_NOTE}
        </HelpTip>
      ) : (
        <HelpTip about="Add a Claude account" links={[HELP_LINKS.authentication]}>
          {HOW_TO_ADD}
        </HelpTip>
      )}
    </form>
  );
}

// The main login's row, with `children` after its name.
function MainLogin({ children }: { children?: ReactNode }) {
  return (
    <li className="settings-row">
      <span>Main login (the account signed in on this Mac)</span>
      {children}
    </li>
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
      The token lasts one year and is stored only in this Mac's Keychain. The account signed in on this Mac stays as it
      is. Sessions on an added account cannot use Remote Control or the claude.ai connectors, publish artifacts, or load
      the skills of your claude.ai account; those on the main login can.
    </p>
  </>
);

// Only names and kinds come back from the back end, never a token or API key.
function ClaudeAccounts() {
  const [accounts, setAccounts] = useState<Account[]>([]);
  const [confirming, setConfirming] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const [automatic, setAutomatic] = useState<boolean | null>(null);
  const [paused, setPaused] = useState<string[]>([]);
  const [thresholds, setThresholds] = useState<Record<string, number>>({});
  const reload = () =>
    Promise.all([
      invoke<Account[]>("list_claude_accounts"),
      invoke<string[]>("list_paused_claude_accounts"),
      invoke<Record<string, number>>("list_claude_account_thresholds"),
    ]).then(
      ([a, p, t]) => {
        setAccounts(a);
        setPaused(p);
        setThresholds(t);
      },
      (e) => setError(String(e)),
    );
  const threshold = (name: string) => thresholds[name] ?? DEFAULT_THRESHOLD;
  useEffect(() => void reload(), []);
  const [trimPrompts, setTrimPrompts] = useState<boolean | null>(null);
  useEffect(
    () =>
      void invoke<Settings>("get_settings").then(
        (s) => {
          setAutomatic(s.automatic);
          setTrimPrompts(s.trim_prompts);
        },
        (e) => setError(String(e)),
      ),
    [],
  );

  const automaticSwitch = <AutomaticSwitch automatic={automatic} busy={busy} run={run} setAutomatic={setAutomatic} />;
  const trimSwitch = <TrimPromptsSwitch on={trimPrompts} busy={busy} run={run} setOn={setTrimPrompts} />;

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

  if (isRemote)
    return (
      <div className="accounts">
        {automaticSwitch}
        <ul className="list accounts-list">
          <MainLogin />
          {accounts.map((a) => (
            <li key={a.name} className="settings-row">
              <AccountName account={a} paused={paused.includes(a.name)} />
            </li>
          ))}
        </ul>
        {trimSwitch}
        {error && <p className="error">{error}</p>}
        <p className="muted">For security reasons, you can only add or remove accounts in Harness on your Mac.</p>
      </div>
    );

  return (
    <div className="accounts">
      {automaticSwitch}
      <ul className="list accounts-list">
        <MainLogin>
          <SwitchAt name={MAIN} label="Main login" percent={threshold(MAIN)} busy={busy} run={run} />
        </MainLogin>
        {accounts.map((a) => (
          <AccountRow
            key={a.name}
            account={a}
            paused={paused.includes(a.name)}
            threshold={threshold(a.name)}
            busy={busy}
            run={run}
            confirming={confirming === a.name}
            setConfirming={setConfirming}
          />
        ))}
      </ul>
      <AddAccount busy={busy} run={run} />
      <MainTokenSetting />
      {trimSwitch}
      {error && <p className="error">{error}</p>}
    </div>
  );
}

export { ClaudeAccounts };
