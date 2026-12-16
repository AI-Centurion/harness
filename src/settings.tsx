import { useEffect, useId, useRef, useState, useSyncExternalStore, type CSSProperties, type ReactNode } from "react";
import { AgentIcon, ConversationIcon } from "./icons";
import { invoke, isRemote } from "./transport";
import { DictatedTextarea } from "./dictation";
import { CopyIcon } from "./CopyIcon";
import { MODELS, openLink, type Persona, type SetupCheck } from "./util";
import { SessionTerminal } from "./terminal";
import { ClaudeAccounts } from "./accounts";
import { PhoneNotifications } from "./phone";
import { setChimesOn } from "./app/useChimes";
import breakPhoto from "./assets/break-bike-1.jpg";

// The method Anthropic's install page marks Recommended for macOS, and that page.
const CLAUDE_INSTALL = "curl -fsSL https://claude.ai/install.sh | bash";
const CLAUDE_INSTALL_DOCS = "https://code.claude.com/docs/en/setup";

const SETUP_LABELS: Record<string, string> = {
  claude: "Claude Code",
  "claude auth login": "Claude Code signed in",
  tmux: "tmux, which keeps sessions running",
  git: "git",
  gh: "GitHub CLI (gh)",
  "gh auth login": "GitHub CLI signed in",
};

// Checklist items the temporary Claude Code session takes care of; the GitHub sign-in comes after it.
const SESSION_ITEMS = ["claude auth login", "tmux", "git", "gh"];

// The first-start setup in the main area of the Mac window, one step at a time, each moved on by the app's own check:
// how to install Claude Code while it is missing; then a temporary Claude Code session, where the user signs in to
// Claude Code and which installs the missing programs; then `gh auth login`. A checklist shows what is found.
function Setup({ check }: { check: SetupCheck }) {
  const [copied, setCopied] = useState(false);
  // The terminal whose program exited (/exit, a crash, or a sign-in that stopped); a new run number starts it again.
  const [ended, setEnded] = useState<string | null>(null);
  const [run, setRun] = useState(0);
  const missing = check.items.filter((i) => !i.found).map((i) => i.name);
  if (missing.includes("claude"))
    return (
      <div className="setup">
        <h2>Install Claude Code</h2>
        <p>Harness runs every session in Claude Code, which is not installed on this Mac.</p>
        <p>Open the Terminal app, paste this command and press Return:</p>
        <div className="setup-command">
          <code>{CLAUDE_INSTALL}</code>
          <button
            aria-label={copied ? "Copied" : "Copy"}
            title={copied ? "Copied" : "Copy"}
            onClick={() => navigator.clipboard.writeText(CLAUDE_INSTALL).then(() => setCopied(true), () => {})}
          >
            <CopyIcon done={copied} />
          </button>
        </div>
        <p className="muted">
          From Anthropic's{" "}
          <a href={CLAUDE_INSTALL_DOCS} onClick={(e) => (e.preventDefault(), invoke("open_url", { url: CLAUDE_INSTALL_DOCS }).catch(() => {}))}>
            Claude Code install page
          </a>
          . This page moves on by itself once Claude Code is installed.
        </p>
      </div>
    );
  const gh = !missing.some((m) => SESSION_ITEMS.includes(m));
  const key = `${gh ? "gh" : "session"}-${run}`;
  return (
    <div className="setup setup-session">
      <div className="setup-head">
        {gh ? (
          <>
            <h2>Sign in to GitHub</h2>
            <p>Answer the questions below, then finish in the browser it opens. This page moves on by itself once you are signed in.</p>
          </>
        ) : (
          <>
            <h2>Finish setting up this Mac</h2>
            <p>
              A temporary Claude Code session installs what Harness still needs. When it asks you to sign in to Claude Code,
              sign in here, and answer its questions yourself. It closes by itself once everything it handles is found.
            </p>
          </>
        )}
        <ul className="setup-list">
          {check.items.map((i) => (
            <li key={i.name} className={i.found ? "found" : undefined}>
              <span aria-hidden>{i.found ? "✓" : "○"}</span> {SETUP_LABELS[i.name] ?? i.name}
              <span className="sr-only">{i.found ? ": found" : ": missing"}</span>
            </li>
          ))}
        </ul>
        {ended === key && (
          <p className="setup-ended">
            {gh ? "The GitHub sign-in ended. If it did not finish, start it again." : "The setup session ended."}{" "}
            <button onClick={() => setRun((r) => r + 1)}>Start it again</button>
          </p>
        )}
      </div>
      <SessionTerminal
        key={key}
        setup={gh ? "gh" : missing}
        shown
        onLink={openLink}
        onExit={() => setEnded(key)}
      />
    </div>
  );
}

type Settings = {
  rules: string;
  model: string;
  relevant_prs_only: boolean;
  folders_location: string;
  notify_mac: boolean;
  auto_update: boolean;
  // Keep the Mac from sleeping when idle while Harness runs, so the phone can reach it.
  keep_awake: boolean;
  // Play a chime when something new needs the user (app/useChimes.ts). On unless switched off here.
  chimes: boolean;
  // At 3 am, give each idle project improvement work (overnight.rs), unless its Claude account has used this percent
  // of its weekly limit.
  overnight_enabled: boolean;
  overnight_threshold: number;
  // Whether the people invited on the tailnet can read Harness and chat (remote.rs). On unless switched off here.
  tailnet_sharing: boolean;
  // How many queue workers run at the same time, across all projects.
  agents_at_once: number;
  // How many working trees the two pools keep together (4 to 16), and how many of them are the queue workers'; the
  // conversations' pool has the rest.
  working_trees_total: number;
  worker_trees: number;
  // The installed memory and the free disk space in GB, read again each time Settings opens, and what they recommend:
  // one agent per 4 GB of memory, one working tree per 4 GB of free disk space. Null when they could not be read.
  ram_gb: number | null;
  free_disk_gb: number | null;
  recommended_agents: number | null;
  recommended_trees: number | null;
  // The size of each working tree's build cache (git/caches.rs), by tree name, workers' trees first; null before
  // get_settings measures them.
  build_caches: { slot: string; bytes: number }[] | null;
  // The --permission-mode workers and conversations start with; empty for Claude's default.
  permission_mode: string;
  // How new workers and conversations run: "terminal" (in tmux) or "json" (claude -p, without a terminal).
  agent_mode: string;
  // Saved at once by set_automatic, not with Save.
  automatic: boolean;
  default_rules: string;
  production_rules: string;
  personas: PersonaStore;
  default_personas: Persona[];
  // From get_plugins, loaded with the rest; its `allowed` is saved with the rest.
  plugins: Plugins;
};
// Claude Code plugins (plugins.rs). org: turned on by the organization, for every agent. yours: the user's own, each
// off for an agent unless `allowed` lists it under the agent's persona name.
type Plugins = { org: string[]; yours: string[]; allowed: Record<string, string[]> };
// The user's personas as saved. newer: defaults that changed in an update after the user edited their copy,
// by name, kept until the user chooses.
type PersonaStore = { personas: Persona[]; newer: Record<string, Persona> };
// The modes `claude --permission-mode` accepts (main.rs PERMISSION_MODES).
const PERMISSION_MODES = ["acceptEdits", "auto", "bypassPermissions", "manual", "dontAsk", "plan"];

// A settings screen: loads its values, lets `children` edit them, and saves them on Save or
// Cmd/Ctrl+Enter. `children` gets null while loading.
function SettingsForm<T>({
  title,
  load,
  save,
  onClose,
  children,
  actions,
}: {
  title: string;
  load: () => Promise<T>;
  save: (values: T) => Promise<unknown>;
  onClose: () => void;
  children: (values: T | null, set: (values: T) => void) => ReactNode;
  // Extra controls at the start of the Cancel/Save row.
  actions?: (values: T | null, set: (values: T) => void) => ReactNode;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  // Unique, so the app Settings opened over a project's settings (Cmd+,) has its own title.
  const titleId = useId();
  const [values, setValues] = useState<T | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  // Focus goes back here on close; done by hand because xterm's hidden textarea may not get it back.
  // Read during the first render, so StrictMode's second effect run cannot replace it.
  const [before] = useState(() => document.activeElement as HTMLElement | null);

  useEffect(() => {
    dialog.current?.showModal();
    load().then(setValues, (e) => setError(String(e)));
    return () => before?.focus();
  }, [before]);

  async function submit() {
    if (!values || saving) return;
    setSaving(true);
    setError(null);
    try {
      await save(values);
      dialog.current?.close();
    } catch (e) {
      setError(String(e));
      setSaving(false);
    }
  }

  return (
    <dialog
      ref={dialog}
      className="connect settings"
      aria-labelledby={titleId}
      onClose={onClose}
      // Escape would close the dialog before the save finishes.
      onCancel={(e) => saving && e.preventDefault()}
    >
      <h2 id={titleId}>{title}</h2>
      {children(values, setValues)}
      {error && <p className="error">{error}</p>}
      <div className="settings-row settings-actions">
        {actions?.(values, setValues)}
        <button className="close" disabled={saving} onClick={() => dialog.current?.close()}>
          Cancel
        </button>
        <button className="close" disabled={!values || saving} data-primary onClick={submit}>
          {saving ? "Saving…" : "Save"}
        </button>
      </div>
    </dialog>
  );
}

const TREES_MIN = 4;
const TREES_MAX = 16;
const clampTrees = (n: number) => Math.min(TREES_MAX, Math.max(TREES_MIN, n));

// The total of working trees, and a slider that splits it between the queue workers' pool (left, green) and the
// conversations' pool (right, orange). Typing a total in passes through numbers below 4 ("12" starts with "1"), so the
// total is clamped when the field loses focus, and the split only by a total in range.
function WorkingTrees({ settings, setSettings }: { settings: Settings | null; setSettings: (s: Settings) => void }) {
  const total = settings?.working_trees_total ?? 8;
  const workers = Math.min(settings?.worker_trees ?? 4, total);
  const setTotal = (n: number) =>
    settings && setSettings({ ...settings, working_trees_total: n, worker_trees: n >= TREES_MIN ? Math.min(settings.worker_trees, n) : settings.worker_trees });
  return (
    <>
      <div className="settings-row count-row working-trees">
        <label>
          Working trees{" "}
          <input
            type="number"
            min={TREES_MIN}
            max={TREES_MAX}
            aria-describedby="working-trees-help"
            disabled={!settings}
            value={total}
            onChange={(e) => setTotal(Math.min(TREES_MAX, Math.max(1, Math.floor(Number(e.target.value)) || 1)))}
            onBlur={() => setTotal(clampTrees(total))}
          />
        </label>
        <span className="split">
          <AgentIcon label="Queue workers" />
          <span className="split-count agent-count">{workers}</span>
          <input
            type="range"
            min={0}
            max={total}
            aria-label="Working trees for queue workers"
            aria-valuetext={`${workers} for queue workers, ${total - workers} for conversations`}
            disabled={!settings}
            value={workers}
            style={{ "--split": `${total ? (workers / total) * 100 : 0}%` } as CSSProperties}
            onChange={(e) => settings && setSettings({ ...settings, worker_trees: Number(e.target.value) })}
          />
          <span className="split-count chat-count">{total - workers}</span>
          <ConversationIcon />
        </span>
        {settings?.free_disk_gb != null && settings.recommended_trees != null && (
          <span className="muted">
            free disk space {settings.free_disk_gb} GB / 4 GB = {settings.recommended_trees} working trees
          </span>
        )}
      </div>
      <p id="working-trees-help" className="muted">
        Each queue item and each conversation that changes files works in a working tree of its own, a separate checkout
        of the repository. The slider splits them between queue workers (left) and conversations (right).
      </p>
      <BuildCaches caches={settings?.build_caches ?? null} />
    </>
  );
}

const gb = (bytes: number) => `${(bytes / 1e9).toFixed(1)} GB`;

// How much disk the working trees' build caches take, in all and per tree; nothing when there are none.
function BuildCaches({ caches }: { caches: { slot: string; bytes: number }[] | null }) {
  if (!caches?.length) return null;
  const total = caches.reduce((sum, c) => sum + c.bytes, 0);
  return (
    <p className="muted build-caches">
      Build caches take {gb(total)} ({caches.map((c) => `${c.slot} ${gb(c.bytes)}`).join(", ")}). The caches of free
      working trees are cleared when free disk space falls below 10 GB.
    </p>
  );
}

// The switch for improvement work on idle projects at 3 am, and the weekly usage from which a project's account is
// too busy for it; the slider waits while the switch is off.
function OvernightSetting({ settings, setSettings }: { settings: Settings | null; setSettings: (s: Settings) => void }) {
  const on = settings?.overnight_enabled ?? false;
  const threshold = settings?.overnight_threshold ?? 70;
  return (
    <>
      <div className="settings-row overnight-row">
        <label>
          <input
            type="checkbox"
            disabled={!settings}
            checked={on}
            onChange={(e) => settings && setSettings({ ...settings, overnight_enabled: e.target.checked })}
          />{" "}
          Improve idle projects overnight
        </label>
        <label className="overnight-threshold">
          Below{" "}
          <input
            type="range"
            min={0}
            max={100}
            aria-label="Weekly usage limit for overnight work"
            aria-valuetext={`${threshold}% of the weekly limit`}
            disabled={!settings || !on}
            value={threshold}
            onChange={(e) => settings && setSettings({ ...settings, overnight_threshold: Number(e.target.value) })}
          />{" "}
          {threshold}% weekly usage
        </label>
      </div>
      <p className="muted">
        At 3 am, while Harness is open, each project with no open pull requests and an empty queue gets one pull request
        that cleans up its worst code, and a Production project also gets a security review. A project is skipped when
        the Claude account its work would run on has used that share of its weekly limit or more. These pull requests
        never merge by themselves.
      </p>
    </>
  );
}

// `onSaved` gets the values once they are stored, so the app applies them without a restart.
function SettingsDialog({ onClose, onSaved }: { onClose: () => void; onSaved: (s: Settings) => void }) {
  const [tab, setTab] = useState<SettingsTab>("General");
  const tabsId = useId();
  return (
    <SettingsForm
      title="Settings"
      load={() =>
        Promise.all([invoke<Omit<Settings, "plugins">>("get_settings"), invoke<Plugins>("get_plugins")]).then(([s, plugins]) => ({ ...s, plugins }))
      }
      save={(s) =>
        invoke("save_settings", {
          rules: s.rules,
          model: s.model,
          relevantPrsOnly: s.relevant_prs_only,
          foldersLocation: s.folders_location,
          notifyMac: s.notify_mac,
          autoUpdate: s.auto_update,
          keepAwake: s.keep_awake,
          chimes: s.chimes,
          overnightEnabled: s.overnight_enabled,
          overnightThreshold: s.overnight_threshold,
          tailnetSharing: s.tailnet_sharing,
          agentsAtOnce: s.agents_at_once,
          workingTreesTotal: clampTrees(s.working_trees_total),
          workerTrees: Math.min(s.worker_trees, clampTrees(s.working_trees_total)),
          permissionMode: s.permission_mode,
          agentMode: s.agent_mode,
          personas: s.personas.personas,
          newerPending: Object.keys(s.personas.newer),
          // Only personas that still exist: a deleted one's choices go with it.
          pluginAllowed: Object.fromEntries(s.personas.personas.map((p) => [p.name, s.plugins.allowed[p.name] ?? []])),
        }).then(() => {
          setChimesOn(s.chimes);
          onSaved(s);
        })
      }
      onClose={onClose}
    >
      {(settings, setSettings) => (
        <>
          <SettingsTabs tab={tab} setTab={setTab} id={tabsId} />
          {/* Every panel stays mounted, so an open persona edit keeps its text when the tab changes. */}
          <div role="tabpanel" id={`${tabsId}-General`} aria-labelledby={`${tabsId}-General-tab`} hidden={tab !== "General"}>
            <div className="settings-row rules-head">
              <h3 id="rules-title">Rules for agents</h3>
              <button
                className="close"
                disabled={!settings}
                onClick={() => settings && setSettings({ ...settings, rules: settings.default_rules })}
              >
                Reset to default
              </button>
            </div>
            <p id="rules-help" className="muted">
              These instructions are given to every agent this app starts for a project's queue and to every
              conversation. Agents that are already running keep the rules they started with.
            </p>
            <DictatedTextarea
              className="rules"
              aria-labelledby="rules-title"
              aria-describedby="rules-help"
              spellCheck={false}
              readOnly={!settings}
              value={settings?.rules ?? ""}
              onValue={(rules) => settings && setSettings({ ...settings, rules })}
            />
            <div className="settings-row">
              <label>
                Model for Meta{" "}
                <select
                  disabled={!settings}
                  value={settings?.model ?? ""}
                  onChange={(e) => settings && setSettings({ ...settings, model: e.target.value })}
                >
                  <option value="">Claude Code's default</option>
                  {MODELS.map((m) => (
                    <option key={m} value={m}>
                      {m}
                    </option>
                  ))}
                </select>
              </label>
            </div>
            <div className="settings-row">
              <label>
                <input
                  type="checkbox"
                  aria-describedby="relevant-prs-help"
                  disabled={!settings}
                  checked={settings?.relevant_prs_only ?? true}
                  onChange={(e) => settings && setSettings({ ...settings, relevant_prs_only: e.target.checked })}
                />{" "}
                Only relevant pull requests
              </label>
            </div>
            <p id="relevant-prs-help" className="muted">
              Pull request lists show only those you opened, reviewed, were asked to review or commented on, and those
              whose branch is checked out in a working tree on this computer. "Show all" in a list shows the rest.
            </p>
            {isRemote ? (
              <PhoneNotifications />
            ) : (
              <div className="settings-row">
                <label>
                  <input
                    type="checkbox"
                    disabled={!settings}
                    checked={settings?.notify_mac ?? true}
                    onChange={(e) => settings && setSettings({ ...settings, notify_mac: e.target.checked })}
                  />{" "}
                  Notifications on this Mac
                </label>
              </div>
            )}
            {!isRemote && (
              <div className="settings-row">
                <label>
                  <input
                    type="checkbox"
                    disabled={!settings}
                    checked={settings?.auto_update ?? false}
                    onChange={(e) => settings && setSettings({ ...settings, auto_update: e.target.checked })}
                  />{" "}
                  Restart automatically when a new version is available
                </label>
              </div>
            )}
            <div className="settings-row">
              <label>
                <input
                  type="checkbox"
                  disabled={!settings}
                  checked={settings?.keep_awake ?? true}
                  onChange={(e) => settings && setSettings({ ...settings, keep_awake: e.target.checked })}
                />{" "}
                Keep this Mac awake while Harness is open
              </label>
            </div>
            <p className="muted">So the phone can reach it and agents keep working. Closing the lid still puts it to sleep.</p>
            <OvernightSetting settings={settings} setSettings={setSettings} />
            <div className="settings-row">
              <label>
                <input
                  type="checkbox"
                  disabled={!settings}
                  checked={settings?.chimes ?? true}
                  onChange={(e) => settings && setSettings({ ...settings, chimes: e.target.checked })}
                />{" "}
                Play a sound when something needs you
              </label>
            </div>
            {!isRemote && (
              <>
                <div className="settings-row">
                  <label>
                    <input
                      type="checkbox"
                      disabled={!settings}
                      checked={settings?.tailnet_sharing ?? true}
                      onChange={(e) => settings && setSettings({ ...settings, tailnet_sharing: e.target.checked })}
                    />{" "}
                    Share Harness with the people you invite on your Tailscale network
                  </label>
                </div>
                <p className="muted">
                  They can read your projects and queues and talk with you in the chat. Switched off, the chat is hidden
                  and only a paired phone gets in.
                </p>
              </>
            )}
            <div className="settings-row">
              <label className="folders-location">
                Folders location{" "}
                <input
                  aria-describedby="folders-location-help"
                  autoComplete="off"
                  spellCheck={false}
                  disabled={!settings}
                  value={settings?.folders_location ?? ""}
                  onChange={(e) => settings && setSettings({ ...settings, folders_location: e.target.value })}
                />
              </label>
            </div>
            <p id="folders-location-help" className="muted">
              Add project context lists the folders inside this one.
            </p>
            <div className="settings-row count-row">
              <label>
                Agents in parallel{" "}
                <input
                  type="number"
                  min={1}
                  aria-describedby="agents-at-once-help"
                  disabled={!settings}
                  value={settings?.agents_at_once ?? 1}
                  onChange={(e) => settings && setSettings({ ...settings, agents_at_once: Math.max(1, Math.floor(Number(e.target.value)) || 1) })}
                />
              </label>
              {settings?.ram_gb != null && settings.recommended_agents != null && (
                <span className="muted">
                  recommended: RAM {settings.ram_gb} GB / 4 = {settings.recommended_agents}
                </span>
              )}
            </div>
            <p id="agents-at-once-help" className="muted">
              How many queue items are worked on at the same time, across all projects. Each runs its own Claude Code.
            </p>
            <WorkingTrees settings={settings} setSettings={setSettings} />
            <div className="settings-row">
              <label className="folders-location">
                Permission mode for workers{" "}
                <select
                  aria-describedby="permission-mode-help"
                  disabled={!settings}
                  value={settings?.permission_mode ?? ""}
                  onChange={(e) => settings && setSettings({ ...settings, permission_mode: e.target.value })}
                >
                  <option value="">Claude's default</option>
                  {PERMISSION_MODES.map((m) => (
                    <option key={m} value={m}>
                      {m}
                    </option>
                  ))}
                </select>
              </label>
            </div>
            <p id="permission-mode-help" className="muted">
              The permission mode queue workers and conversations start in.
            </p>
            <div className="settings-row">
              <label className="folders-location">
                How new agents run{" "}
                <select
                  aria-describedby="agent-mode-help"
                  disabled={!settings}
                  value={settings?.agent_mode ?? "json"}
                  onChange={(e) => settings && setSettings({ ...settings, agent_mode: e.target.value })}
                >
                  <option value="json">Without a terminal</option>
                  <option value="terminal">In a terminal</option>
                </select>
              </label>
            </div>
            <p id="agent-mode-help" className="muted">
              How queue workers, conversations and Meta started from now on run. Without a terminal, Claude Code runs in the
              background, answers come from Harness's own question cards, and an agent stopped by a sleep or restart of
              the Mac starts again by itself; the Terminal tab on its page moves it into a terminal. In a terminal,
              each has a tmux pane you can open.
            </p>
          </div>
          <div role="tabpanel" id={`${tabsId}-Accounts`} aria-labelledby={`${tabsId}-Accounts-tab`} hidden={tab !== "Accounts"}>
            <ClaudeAccounts />
          </div>
          <div role="tabpanel" id={`${tabsId}-Personas`} aria-labelledby={`${tabsId}-Personas-tab`} hidden={tab !== "Personas"}>
            <Personas settings={settings} setSettings={setSettings} />
          </div>
        </>
      )}
    </SettingsForm>
  );
}

const SETTINGS_TABS = ["General", "Accounts", "Personas"] as const;
type SettingsTab = (typeof SETTINGS_TABS)[number];

// The tab row at the top of Settings. Arrow keys, Home and End move between tabs and select them.
function SettingsTabs({ tab, setTab, id }: { tab: SettingsTab; setTab: (t: SettingsTab) => void; id: string }) {
  const row = useRef<HTMLDivElement>(null);
  const go = (t: SettingsTab) => {
    setTab(t);
    row.current?.querySelector<HTMLElement>(`#${CSS.escape(`${id}-${t}-tab`)}`)?.focus();
  };
  return (
    <div
      ref={row}
      className="settings-tabs"
      role="tablist"
      aria-label="Settings"
      onKeyDown={(e) => {
        const i = SETTINGS_TABS.indexOf(tab);
        const n = SETTINGS_TABS.length;
        const to = { ArrowRight: (i + 1) % n, ArrowLeft: (i + n - 1) % n, Home: 0, End: n - 1 }[e.key];
        if (to === undefined) return;
        e.preventDefault();
        go(SETTINGS_TABS[to]);
      }}
    >
      {SETTINGS_TABS.map((t) => (
        <button
          key={t}
          id={`${id}-${t}-tab`}
          role="tab"
          aria-selected={tab === t}
          aria-controls={`${id}-${t}`}
          tabIndex={tab === t ? 0 : -1}
          onClick={() => setTab(t)}
        >
          {t}
        </button>
      ))}
    </div>
  );
}

// A persona's fields as text, to show a newer default next to the user's copy.
const personaText = (p: Persona) =>
  [
    `Description: ${p.description}`,
    `Model: ${p.model || "No model of its own"}`,
    `Tools: ${p.tools || "Every tool"}`,
    "",
    p.body,
  ].join("\n");

// The default that came with an update, below the user's own copy, with the choice between them.
function NewerDefault({ what, text, useNew, keep }: { what: string; text: string; useNew: () => void; keep: () => void }) {
  return (
    <>
      <div className="settings-row">
        <span>An update to Harness brought a new default for {what}. You have changed your copy above, so it was kept. The new default:</span>
      </div>
      <textarea className="rules" aria-label="The new default" readOnly spellCheck={false} value={text} />
      <div className="settings-row">
        <button className="close" onClick={useNew}>
          Use the new default
        </button>
        <button className="close" onClick={keep}>
          Keep mine
        </button>
      </div>
    </>
  );
}

// The Personas section of Settings. An open persona is edited as a draft: its Save puts the draft in the list,
// Cancel drops it. The list is kept with the other settings and stored by the dialog's Save.
function Personas({ settings, setSettings }: { settings: Settings | null; setSettings: (s: Settings) => void }) {
  // openAt: the open persona's place in the list, or -1 for one added and not yet saved.
  const [openAt, setOpenAt] = useState<number | null>(null);
  const [draft, setDraft] = useState<Persona | null>(null);
  const [deletingAt, setDeletingAt] = useState<number | null>(null);
  if (!settings) return null;
  const store = settings.personas;
  const setStore = (change: Partial<PersonaStore>) => setSettings({ ...settings, personas: { ...store, ...change } });
  const list = store.personas;
  const setList = (personas: Persona[]) => setStore({ personas });
  const close = () => {
    setOpenAt(null);
    setDraft(null);
  };
  const openPersona = (at: number, persona: Persona) => {
    setOpenAt(at);
    setDraft(persona);
  };
  const missingDefaults = settings.default_personas.filter((d) => !list.some((p) => p.name === d.name));
  return (
    <div className="accounts">
      <h3 id="personas-title">Personas</h3>
      <p className="muted">
        Every kind of agent Harness starts. Most work on a project's queue, and the triager picks one for each new item.
        Each has its own model, its own instructions and a short list of tools, so it starts with less in its context
        than an agent with every tool. The ones marked Harness are Harness's own agents: you can change their
        instructions and model, but not their name or tools, and they cannot be deleted. Changes take effect when an
        agent next starts.
      </p>
      <ul className="list accounts-list" aria-labelledby="personas-title">
        {list.map((persona, i) => (
          <li key={i} className="settings-row">
            {deletingAt === i ? (
              <ConfirmPersonaDelete
                name={persona.name}
                onDelete={() => {
                  setList(list.filter((_, j) => j !== i));
                  setDeletingAt(null);
                  close();
                }}
                onCancel={() => setDeletingAt(null)}
              />
            ) : (
              <PersonaSummary persona={persona} hasNewer={!!store.newer[persona.name]} isOpen={openAt === i} onOpen={() => openPersona(i, persona)} onDelete={() => setDeletingAt(i)} />
            )}
          </li>
        ))}
      </ul>
      {draft && openAt !== null && (
        <PersonaEditor
          draft={draft}
          setDraft={setDraft}
          newer={store.newer[draft.name]}
          onTakeNewer={(newer) => {
            setStore({ personas: list.map((q, j) => (j === openAt ? newer : q)), newer: dropNewerDefault(store.newer, draft.name) });
            setDraft(newer);
          }}
          onKeepMine={() => setStore({ newer: dropNewerDefault(store.newer, draft.name) })}
          onCancel={close}
          onSave={() => {
            setSettings(applyPersonaDraft(settings, openAt, draft));
            close();
          }}
        />
      )}
      <div className="settings-row">
        <button
          className="close"
          onClick={() => {
            openPersona(-1, { name: "", description: "", model: "opus", tools: "Bash, Read, Edit, Write, SendMessage", body: "", role: "" });
          }}
        >
          Add persona
        </button>
        {missingDefaults.length > 0 && (
          <button className="close" onClick={() => setList([...list, ...missingDefaults])}>
            Restore {missingDefaults.map((d) => d.name).join(", ")}
          </button>
        )}
      </div>
      <PluginMatrix settings={settings} setSettings={setSettings} />
    </div>
  );
}

// The newer defaults without the one for `name`. Either choice settles a newer default: it is dropped from newer, and
// the save records the choice.
const dropNewerDefault = (newer: Record<string, Persona>, name: string) => Object.fromEntries(Object.entries(newer).filter(([newerName]) => newerName !== name));

// The settings with `draft` saved at place `at` in the persona list, or added at its end when `at` is -1.
function applyPersonaDraft(settings: Settings, at: number, draft: Persona): Settings {
  const list = settings.personas.personas;
  const personas = at >= 0 ? list.map((q, j) => (j === at ? draft : q)) : [...list, draft];
  // A renamed persona keeps the plugins its agents may load.
  const was = at >= 0 ? list[at].name : null;
  const { [was ?? ""]: kept, ...rest } = settings.plugins.allowed;
  const allowed = was !== null && was !== draft.name && kept ? { ...rest, [draft.name]: kept } : settings.plugins.allowed;
  return { ...settings, personas: { ...settings.personas, personas }, plugins: { ...settings.plugins, allowed } };
}

// A persona's row while its deletion waits for the user's yes.
function ConfirmPersonaDelete({ name, onDelete, onCancel }: { name: string; onDelete: () => void; onCancel: () => void }) {
  return (
    <>
      <span>Delete the persona {name || "with no name"}?</span>
      <span className="accounts-confirm">
        <button className="close" onClick={onDelete}>
          Delete
        </button>
        <button className="close" autoFocus onClick={onCancel}>
          Cancel
        </button>
      </span>
    </>
  );
}

// A persona's row in the list: its name, a Harness badge for Harness's own, its description, and Open and Delete.
function PersonaSummary({ persona, hasNewer, isOpen, onOpen, onDelete }: { persona: Persona; hasNewer: boolean; isOpen: boolean; onOpen: () => void; onDelete: () => void }) {
  return (
    <>
      <span>
        <strong>{persona.name || "(no name)"}</strong> {persona.role && <span className="persona-role">Harness</span>}{" "}
        <span className="muted">{persona.description}</span>
        {hasNewer && <span className="muted"> (a newer default is available)</span>}
      </span>
      <span className="accounts-confirm">
        <button className="close" aria-expanded={isOpen} disabled={isOpen} onClick={onOpen}>
          Open
        </button>
        {!persona.role && (
          <button className="close" aria-label={`Delete ${persona.name}`} onClick={onDelete}>
            Delete
          </button>
        )}
      </span>
    </>
  );
}

// The open persona's fields, its newer default if an update brought one, and Cancel and Save.
function PersonaEditor({
  draft,
  setDraft,
  newer,
  onTakeNewer,
  onKeepMine,
  onCancel,
  onSave,
}: {
  draft: Persona;
  setDraft: (update: (d: Persona | null) => Persona | null) => void;
  newer: Persona | undefined;
  onTakeNewer: (newer: Persona) => void;
  onKeepMine: () => void;
  onCancel: () => void;
  onSave: () => void;
}) {
  const edit = (change: Partial<Persona>) => setDraft((d) => d && { ...d, ...change });
  return (
    <div className="persona-edit">
      <div className="settings-row">
        <label className="folders-location">
          Name{" "}
          <input
            aria-describedby="persona-name-help"
            autoComplete="off"
            spellCheck={false}
            readOnly={!!draft.role}
            value={draft.name}
            onChange={(e) => edit({ name: e.target.value })}
          />
        </label>
        <label>
          Model{" "}
          <select value={draft.model} onChange={(e) => edit({ model: e.target.value })}>
            <option value="">{draft.role ? "Harness's default" : "No model of its own"}</option>
            {MODELS.map((m) => (
              <option key={m} value={m}>
                {m}
              </option>
            ))}
          </select>
        </label>
      </div>
      <p id="persona-name-help" className="muted">
        {draft.role ? "Harness's own agents keep their names." : "Lower-case letters, digits and hyphens."}
      </p>
      <div className="settings-row">
        <label className="folders-location">
          Description <input autoComplete="off" value={draft.description} onChange={(e) => edit({ description: e.target.value })} />
        </label>
      </div>
      {draft.role ? (
        <p className="muted">
          Tools: {draft.tools || "the Harness tools only"}. Harness sets these, so the agent's answers keep the shape
          Harness reads.
        </p>
      ) : (
        <>
          <div className="settings-row">
            <label className="folders-location">
              Tools{" "}
              <input aria-describedby="persona-tools-help" autoComplete="off" spellCheck={false} value={draft.tools} onChange={(e) => edit({ tools: e.target.value })} />
            </label>
          </div>
          <p id="persona-tools-help" className="muted">
            Claude Code tool names, separated by commas, for example Bash, Read, Edit. Leave empty for every tool.
          </p>
        </>
      )}
      <DictatedTextarea
        className="rules"
        aria-label={`Instructions for ${draft.name}`}
        spellCheck={false}
        value={draft.body}
        onValue={(body) => edit({ body })}
      />
      {newer && <NewerDefault what="this persona" text={personaText(newer)} useNew={() => onTakeNewer(newer)} keep={onKeepMine} />}
      <div className="settings-row settings-actions">
        <button className="close" onClick={onCancel}>
          Cancel
        </button>
        <button className="close" onClick={onSave}>
          Save
        </button>
      </div>
    </div>
  );
}

// Which Claude Code plugins each persona's agents load: a row per plugin, a column per persona. The organization's
// load for every agent and cannot be changed here; the user's are off for an agent unless ticked under its persona.
function PluginMatrix({ settings, setSettings }: { settings: Settings; setSettings: (s: Settings) => void }) {
  const { org, yours, allowed } = settings.plugins;
  const personas = settings.personas.personas;
  const toggle = (persona: string, id: string, on: boolean) => {
    const list = (allowed[persona] ?? []).filter((x) => x !== id);
    setSettings({ ...settings, plugins: { ...settings.plugins, allowed: { ...allowed, [persona]: on ? [...list, id] : list } } });
  };
  return (
    <>
      <h3 id="plugins-title">Plugins</h3>
      <p className="muted">
        The Claude Code plugins each persona's agents load. A plugin can run code every time an agent starts, so your own
        plugins are off for Harness's agents unless you tick them here. Plugins your organization turns on load for every
        agent, and only your organization can turn them off. Plugins a repository turns on load as the repository says.
      </p>
      {org.length + yours.length === 0 ? (
        <p className="muted">No plugins are installed.</p>
      ) : (
        <div className="plugin-matrix">
          <table aria-labelledby="plugins-title">
            <thead>
              <tr>
                <th scope="col">Plugin</th>
                {personas.map((p) => (
                  <th scope="col" key={p.name} className="slanted">
                    <span>{p.name}</span>
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {org.map((id) => (
                <tr key={`org-${id}`}>
                  <th scope="row">
                    {id} <span className="muted">(your organization)</span>
                  </th>
                  {personas.map((p) => (
                    <td key={p.name}>
                      <input type="checkbox" checked disabled aria-label={`${id} for ${p.name}: on, set by your organization`} />
                    </td>
                  ))}
                </tr>
              ))}
              {yours.map((id) => (
                <tr key={id}>
                  <th scope="row">{id}</th>
                  {personas.map((p) => (
                    <td key={p.name}>
                      <input
                        type="checkbox"
                        checked={allowed[p.name]?.includes(id) ?? false}
                        onChange={(e) => toggle(p.name, id, e.target.checked)}
                        aria-label={`${id} for ${p.name}`}
                      />
                    </td>
                  ))}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </>
  );
}

// Minutes (since the epoch) in which the Mac window had any mouse or keyboard input, kept for 24 hours across restarts.
// A run of such minutes with no pause longer than BREAK_GAP minutes is continuous use; BREAK_AFTER minutes of it opens
// the Take a break dialog. Closing that dialog starts the run again from there.
const HANDS_ON_KEY = "handsOnMinutes";
const BREAK_KEY = "breakTaken";
const BREAK_MINUTES_KEY = "breakMinutes"; // minutes in which "I took a break" was answered, kept 24 hours
const BREAK_SKIPS_KEY = "breakSkips"; // "I'm in the zone" answers in a row since the last "I took a break"
const BREAK_GAP = 5;
const BREAK_AFTER = 120;
const handsOn = (() => {
  const minute = () => Math.floor(Date.now() / 60_000);
  let minutes: number[] = JSON.parse(localStorage.getItem(HANDS_ON_KEY) || "[]");
  let breakTaken = Number(localStorage.getItem(BREAK_KEY)) || 0;
  let breaks: number[] = JSON.parse(localStorage.getItem(BREAK_MINUTES_KEY) || "[]");
  let skips = Number(localStorage.getItem(BREAK_SKIPS_KEY)) || 0;
  const listeners = new Set<() => void>();
  return {
    subscribe: (l: () => void) => (listeners.add(l), () => void listeners.delete(l)),
    get: () => minutes,
    mark() {
      const now = minute();
      if (minutes[minutes.length - 1] === now) return;
      minutes = [...minutes.filter((m) => m > now - 1440), now];
      localStorage.setItem(HANDS_ON_KEY, JSON.stringify(minutes));
      listeners.forEach((l) => l());
    },
    // Minutes from the start of the current run of use to now; 0 once the last input is more than BREAK_GAP ago.
    run() {
      let start = minute();
      if (!minutes.length || start - minutes[minutes.length - 1] > BREAK_GAP) return 0;
      for (let i = minutes.length - 1; i >= 0 && minutes[i] > breakTaken && start - minutes[i] <= BREAK_GAP; i--) start = minutes[i];
      return minute() - start + 1;
    },
    takeBreak() {
      breakTaken = minute();
      localStorage.setItem(BREAK_KEY, String(breakTaken));
    },
    breaks: () => breaks,
    skips: () => skips,
    answer(took: boolean) {
      skips = took ? 0 : skips + 1;
      localStorage.setItem(BREAK_SKIPS_KEY, String(skips));
      if (!took) return;
      breaks = [...breaks.filter((b) => b > minute() - 1440), minute()];
      localStorage.setItem(BREAK_MINUTES_KEY, JSON.stringify(breaks));
      listeners.forEach((l) => l());
    },
  };
})();

// Under the Claude usage rows on the Mac: how many minutes of each hour of today had input in this window.
// shortcut: the figure updates only when a new minute of input arrives, so it can stay high while the Mac sits idle.
function HandsOnTime() {
  const minutes = useSyncExternalStore(handsOn.subscribe, handsOn.get);
  const breaks = handsOn.breaks();
  // One bar per local hour of today, 0 to 23; hours that have not happened yet stay empty.
  const midnight = new Date().setHours(0, 0, 0, 0) / 60_000;
  const hours = Array.from({ length: 24 }, (_, i) => {
    const start = midnight + i * 60;
    const inHour = (m: number) => m >= start && m < start + 60;
    return { start, count: minutes.filter(inHour).length, breaks: breaks.filter(inHour) };
  });
  const clock = (m: number) => new Date(m * 60_000).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit", hourCycle: "h23" });
  return (
    <div className="muted account-usage" title="Minutes in each hour of today with any mouse or keyboard input in Harness">
      <div className="hands-on-bars" role="img" aria-label="Share of each hour of today with input in Harness">
        {hours.map(({ start, count, breaks }) => (
          <div
            key={start}
            title={`${new Date(start * 60_000).toLocaleTimeString([], { hour: "numeric" })}: ${Math.round((count / 60) * 100)}% (${count} min)${breaks.map((b) => `, break at ${clock(b)}`).join("")}`}
          >
            <span style={{ height: `${(count / 60) * 100}%` }} />
            {breaks.map((b) => (
              <i key={b} className="break-line" style={{ left: `${((b - start) / 60) * 100}%` }} />
            ))}
          </div>
        ))}
        <div className="hour-labels">
          {[0, 6, 12, 18, 24].map((h) => (
            <b key={h} style={{ left: `${(h / 24) * 100}%` }}>
              {h}
            </b>
          ))}
        </div>
      </div>
    </div>
  );
}

// Opens once the current run of use reaches BREAK_AFTER minutes; closing it starts the run again. After a skipped
// break, the next one shows a photo of a cyclist and sassier buttons.
function BreakAlert() {
  useSyncExternalStore(handsOn.subscribe, handsOn.get);
  const dialog = useRef<HTMLDialogElement>(null);
  const [pushy, setPushy] = useState(false);
  const due = handsOn.run() >= BREAK_AFTER;
  useEffect(() => {
    if (!due || dialog.current?.open) return;
    setPushy(handsOn.skips() >= 1);
    dialog.current?.showModal();
  }, [due]);
  return (
    <dialog ref={dialog} className="connect" aria-labelledby="break-title" onClose={handsOn.takeBreak}>
      <h2 id="break-title">Take a break</h2>
      <p>You have been using Harness for {BREAK_AFTER / 60} hours without a pause of more than {BREAK_GAP} minutes.</p>
      {pushy && (
        <figure className="break-photo">
          <img src={breakPhoto} alt="A smiling cyclist in a helmet and sunglasses, standing with a bike on a sunny desert trail" />
          <figcaption>Look at this person. Outside. Healthy. Could be you...</figcaption>
        </figure>
      )}
      <div className="settings-row settings-actions">
        <button
          type="button"
          className="close"
          onClick={() => {
            handsOn.answer(false);
            dialog.current?.close();
          }}
        >
          {pushy ? "Don't sass me, robot!" : "Not now, I'm in the zone!"}
        </button>
        <button
          type="button"
          className="close"
          data-primary
          onClick={() => {
            handsOn.answer(true);
            dialog.current?.close();
          }}
        >
          {pushy ? "Fine! I'm going!" : "I took a break, thank you!"}
        </button>
      </div>
    </dialog>
  );
}

// Opens when an agent's start found a Claude Code plugin of the user's that Harness has not asked about yet
// (plugins.rs). It stays off for every agent until answered, so it cannot be dismissed without an answer.
function NewPluginAlert() {
  const dialog = useRef<HTMLDialogElement>(null);
  const [pending, setPending] = useState<string[]>([]);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    const load = () => invoke<string[]>("pending_plugins").then(setPending, () => {});
    load();
    const timer = setInterval(load, 5000);
    return () => clearInterval(timer);
  }, []);
  const id = pending[0];
  useEffect(() => {
    if (id && !dialog.current?.open) dialog.current?.showModal();
    if (!id && dialog.current?.open) dialog.current.close();
  }, [id]);
  const answer = (allow: boolean) =>
    invoke("decide_plugin", { id, allow }).then(
      () => {
        setError(null);
        setPending((p) => p.slice(1));
      },
      (e) => setError(String(e)),
    );
  return (
    <dialog ref={dialog} className="connect" aria-labelledby="new-plugin-title" onCancel={(e) => e.preventDefault()}>
      <h2 id="new-plugin-title">New plugin: {id}</h2>
      <p>
        An agent Harness started found a Claude Code plugin you installed, {id}. A plugin can run code every time an agent
        starts, and a slow one slows every agent, so Harness keeps it off for its agents unless you let it through.
      </p>
      <p className="muted">You can change this later for each persona in Settings, under Personas.</p>
      {error && <p className="error">{error}</p>}
      <div className="settings-row settings-actions">
        <button type="button" className="close" onClick={() => answer(false)}>
          No, keep it off in Harness
        </button>
        <button type="button" className="close" data-primary onClick={() => answer(true)}>
          Yes, give it to every agent
        </button>
      </div>
    </dialog>
  );
}

// Tells the Mac app the user is at this window, so it holds phone notifications back (push.rs). Capture phase, so a
// terminal or input that stops an event still counts; at most once every 5 seconds. Never on the phone.
if (!isRemote) {
  let last = 0;
  const using = () => {
    handsOn.mark();
    if (Date.now() - last < 5000) return;
    last = Date.now();
    invoke("mac_in_use").catch(() => {});
  };
  for (const type of ["mousemove", "mousedown", "keydown", "wheel"]) addEventListener(type, using, { capture: true, passive: true });
}

export { BreakAlert, HandsOnTime, NewPluginAlert, SettingsDialog, SettingsForm, Setup };
export type { Settings };
