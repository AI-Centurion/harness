import { useEffect, useRef, useState, type FormEvent, type KeyboardEvent, type RefObject } from "react";
import { invoke } from "./transport";
import { DictatedTextarea } from "./dictation";
import { type Account, baseName, type Folder, type Project, type Session, useDraft } from "./util";
import { SettingsForm } from "./settings";
import { type DirEntry, useDir } from "./files";
import { type DeviceRequest, type Devices, type Person, type Whoami, asking, lastSeen, matching, useDevices } from "./sharing";
import type { ChatInfo, ChatProject } from "./chat";

export function ConnectDialog({
  sessions,
  linked,
  onToggle,
  onClose,
}: {
  sessions: (Session & { bridgeSessionId: string })[];
  linked: string[];
  onToggle: (sessionId: string, connected: boolean) => Promise<string | null>;
  onClose: () => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [error, setError] = useState<string | null>(null);

  // showModal gives Escape-to-close, a focus trap and focus return for free.
  useEffect(() => dialog.current?.showModal(), []);

  async function toggle(sessionId: string, connected: boolean) {
    setError(await onToggle(sessionId, connected));
  }

  return (
    <dialog ref={dialog} className="connect" aria-labelledby="connect-title" onClose={onClose}>
      <h2 id="connect-title">Connect to a Remote Control session</h2>
      {sessions.length === 0 ? (
        <p className="muted">No Claude sessions with Remote Control are running on this computer.</p>
      ) : (
        <ul className="list">
          {sessions.map((s) => (
            <li key={s.bridgeSessionId}>
              <label className="session">
                <input
                  type="checkbox"
                  checked={linked.includes(s.bridgeSessionId)}
                  onChange={(e) => toggle(s.bridgeSessionId, e.target.checked)}
                />
                <span>
                  <span>{s.name ?? "Untitled session"}</span>
                  <span className="muted">{s.cwd}</span>
                </span>
              </label>
            </li>
          ))}
        </ul>
      )}
      {error && <p className="error">{error}</p>}
      <button className="close" data-primary onClick={() => dialog.current?.close()}>
        Close
      </button>
    </dialog>
  );
}

// Closes a dialog, which fires its `close` event and so its onClose.
function closeDialog(dialog: RefObject<HTMLDialogElement | null>) {
  dialog.current?.close();
}

// The Cancel button at the foot of a dialog, off while the dialog's work runs.
function CancelButton({ dialog, disabled }: { dialog: RefObject<HTMLDialogElement | null>; disabled: boolean }) {
  return (
    <button type="button" className="close" disabled={disabled} onClick={() => closeDialog(dialog)}>
      Cancel
    </button>
  );
}

const isArrowKey = (key: string) => key === "ArrowDown" || key === "ArrowUp";

// The highlighted option after an arrow key: down stops at the last of `count` options, and up from the first goes back
// to -1, the typed text.
function stepHighlight(active: number, key: string, count: number) {
  return key === "ArrowDown" ? Math.min(active + 1, count - 1) : Math.max(active - 1, -1);
}

// Runs `onAdd` with the dialog's value: the dialog closes on success, and shows the error it returns otherwise.
function useAddThenClose(onAdd: (value: string) => Promise<string | null>, dialog: RefObject<HTMLDialogElement | null>) {
  const [adding, setAdding] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function add(value: string) {
    setAdding(true);
    const err = await onAdd(value);
    if (!err) return closeDialog(dialog);
    setError(err);
    setAdding(false);
  }

  return { adding, error, setError, add };
}

// Kept for the app run, so the dialog suggests at once when opened again; refreshed on each open.
let repoCache: string[] = [];

// The repositories `gh` can see, and a note when it could not list them.
function useRepoSuggestions() {
  const [repos, setRepos] = useState(repoCache);
  const [note, setNote] = useState<string | null>(null);

  useEffect(() => {
    invoke<string[]>("repo_suggestions").then(
      (r) => setRepos((repoCache = r)),
      (e) => setNote(`No suggestions: ${e}`),
    );
  }, []);

  return { repos, note };
}

const CLONE_URL = /^(https?:|git@|ssh:)/;

// Typed text gets suggestions unless it is blank, a clone URL, or a suggestion exactly.
function shouldSuggest(typed: string, repos: string[]) {
  return !!typed && !CLONE_URL.test(typed) && !repos.some((r) => r.toLowerCase() === typed);
}

// The best eight of `repos` for the typed text, while `suggest` is on; none while it is off.
function useRankedRepos(suggest: boolean, typed: string, repos: string[]) {
  const [ranked, setRanked] = useState<string[]>([]);

  useEffect(() => {
    if (!suggest) return;
    let current = true;
    invoke<string[]>("rank_repos", { query: typed, repos }).then(
      (r) => current && setRanked(r.slice(0, 8)),
      () => current && setRanked([]),
    );
    // A reply to earlier text is dropped.
    return () => {
      current = false;
    };
  }, [suggest, typed, repos]);

  return suggest ? ranked : [];
}

// The repository field's list of suggestions: which show, which is highlighted, and the keys that move through them.
function useRepoCombobox(repo: string, setRepo: (repo: string) => void, cloning: boolean, repos: string[]) {
  const [listOpen, setListOpen] = useState(false);
  const [active, setActive] = useState(-1);

  const typed = repo.trim().toLowerCase();
  // Nothing while cloning, nor once the list is closed.
  const matches = useRankedRepos(listOpen && !cloning && shouldSuggest(typed, repos), typed, repos);
  const highlighted = matches[active];

  function pick(r: string) {
    setRepo(r);
    setListOpen(false);
  }

  function onKeyDown(e: KeyboardEvent<HTMLInputElement>) {
    if (!matches.length) return;
    if (isArrowKey(e.key)) {
      e.preventDefault();
      // Up from the first suggestion goes back to the typed text.
      setActive((a) => stepHighlight(a, e.key, matches.length));
    } else if (e.key === "Enter" && highlighted) {
      e.preventDefault();
      pick(highlighted);
    } else if (e.key === "Escape") {
      e.preventDefault();
      setListOpen(false);
    }
  }

  function onChange(value: string) {
    setRepo(value);
    setListOpen(true);
    setActive(-1);
  }

  return { matches, active, highlighted, pick, onKeyDown, onChange, onBlur: () => setListOpen(false) };
}

type RepoCombobox = ReturnType<typeof useRepoCombobox>;

function RepoField({ repo, cloning, error, combobox }: { repo: string; cloning: boolean; error: string | null; combobox: RepoCombobox }) {
  const { matches, active, highlighted } = combobox;
  return (
    <div className="repo-field">
      <input
        id="repo-input"
        role="combobox"
        aria-expanded={matches.length > 0}
        aria-controls="repo-options"
        aria-autocomplete="list"
        aria-activedescendant={highlighted ? `repo-option-${active}` : undefined}
        placeholder="owner/name or clone URL"
        autoComplete="off"
        spellCheck={false}
        // Read-only, not disabled, so focus stays in the field while cloning.
        readOnly={cloning}
        value={repo}
        onChange={(e) => combobox.onChange(e.target.value)}
        onKeyDown={combobox.onKeyDown}
        onBlur={combobox.onBlur}
        aria-invalid={error ? true : undefined}
        aria-describedby={error ? "repo-error" : undefined}
      />
      <ul id="repo-options" role="listbox" aria-label="Suggestions" className="repo-options" hidden={!matches.length}>
        {matches.map((r, i) => (
          <li
            key={r}
            id={`repo-option-${i}`}
            role="option"
            aria-selected={i === active}
            // Keeps focus in the field, so its blur does not close the list before the click.
            onMouseDown={(e) => e.preventDefault()}
            onClick={() => combobox.pick(r)}
          >
            {r}
          </li>
        ))}
      </ul>
    </div>
  );
}

function RepoActions({ dialog, cloning, blank }: { dialog: RefObject<HTMLDialogElement | null>; cloning: boolean; blank: boolean }) {
  return (
    <div className="settings-row settings-actions">
      <CancelButton dialog={dialog} disabled={cloning} />
      <button className="close" disabled={blank || cloning} data-primary>
        {cloning ? "Cloning…" : "Add"}
      </button>
    </div>
  );
}

// Clones a GitHub repository into the project's folder. Suggests the repositories `gh` can see;
// any owner/name or clone URL can be typed instead.
export function RepoDialog({ onAdd, onClose }: { onAdd: (repo: string) => Promise<string | null>; onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  // showModal focuses the field, the first control.
  useEffect(() => dialog.current?.showModal(), []);
  const [repo, setRepo] = useState("");
  const { adding: cloning, error, add } = useAddThenClose(onAdd, dialog);
  const { repos, note } = useRepoSuggestions();
  const combobox = useRepoCombobox(repo, setRepo, cloning, repos);

  function submit(e: FormEvent) {
    e.preventDefault();
    if (!repo.trim() || cloning) return;
    add(repo.trim());
  }

  return (
    <dialog
      ref={dialog}
      className="connect repo-dialog"
      aria-labelledby="repo-title"
      onClose={onClose}
      // Escape waits for the clone, so its result is not lost, and closes an open list first.
      onCancel={(e) => (cloning || combobox.matches.length) && e.preventDefault()}
    >
      <h2 id="repo-title">Add repository</h2>
      <form onSubmit={submit}>
        <label className="repo-label" htmlFor="repo-input">
          Repository
        </label>
        <RepoField repo={repo} cloning={cloning} error={error} combobox={combobox} />
        {note && <p className="muted repo-note">{note}</p>}
        {error && (
          <p id="repo-error" className="error">
            {error}
          </p>
        )}
        <RepoActions dialog={dialog} cloning={cloning} blank={!repo.trim()} />
      </form>
    </dialog>
  );
}

type FolderOptions = { location: string; folders: { name: string; path: string }[] };

// Puts the focus back, on close, on what had it on opening, when that is still on the page, as the empty project's Add
// folder button is.
function useRestoreFocus() {
  const [before] = useState(() => document.activeElement as HTMLElement | null);
  useEffect(() => () => void (before?.isConnected && before.focus()), [before]);
}

// The folders whose name contains the typed text, leaving out the project's own contexts.
function filterFolders(folders: FolderOptions["folders"], projectContexts: Folder[], typed: string) {
  return folders.filter((o) => !projectContexts.some((f) => f.path === o.path) && o.name.toLowerCase().includes(typed));
}

// The folder Enter adds: the highlighted one, or the only one left when none is.
function findEnterFolder(matches: FolderOptions["folders"], active: number) {
  return matches[active] ?? (matches.length === 1 ? matches[0] : undefined);
}

function FolderLocation({ options, error }: { options: FolderOptions | null; error: string | null }) {
  if (options)
    return (
      <p id="folder-location" className="muted repo-note">
        Folders in {options.location}
      </p>
    );
  if (error) return null;
  return (
    <p id="folder-location" className="muted repo-note">
      Loading folders…
    </p>
  );
}

// The filter field and the folders it leaves, once there are folders in the location.
function FolderPicker({
  options,
  projectContexts,
  adding,
  phone,
  onPick,
}: {
  options: FolderOptions;
  projectContexts: Folder[];
  adding: boolean;
  phone: boolean;
  onPick: (path: string) => void;
}) {
  const [filter, setFilter] = useState("");
  const [active, setActive] = useState(-1);

  const typed = filter.trim().toLowerCase();
  const matches = filterFolders(options.folders, projectContexts, typed);
  const highlighted = findEnterFolder(matches, active);

  function onKeyDown(e: KeyboardEvent<HTMLInputElement>) {
    if (isArrowKey(e.key)) {
      e.preventDefault();
      setActive((a) => stepHighlight(a, e.key, matches.length));
    } else if (e.key === "Enter" && highlighted) {
      e.preventDefault();
      onPick(highlighted.path);
    }
  }

  return (
    <>
      <input
        aria-label="Filter folders"
        // Shown once the folders have loaded, so showModal could not focus it.
        autoFocus={!phone}
        role="combobox"
        aria-expanded={matches.length > 0}
        aria-controls="folder-options"
        aria-autocomplete="list"
        aria-activedescendant={matches[active] ? `folder-option-${active}` : undefined}
        placeholder="Filter"
        autoComplete="off"
        spellCheck={false}
        readOnly={adding}
        value={filter}
        onChange={(e) => {
          setFilter(e.target.value);
          setActive(-1);
        }}
        onKeyDown={onKeyDown}
      />
      <ul id="folder-options" role="listbox" aria-label="Folders" className="repo-options folder-options">
        {matches.map((o, i) => (
          <li
            key={o.path}
            id={`folder-option-${i}`}
            role="option"
            aria-selected={i === active}
            // Keeps focus in the field.
            onMouseDown={(e) => e.preventDefault()}
            onClick={() => onPick(o.path)}
          >
            {o.name}
          </li>
        ))}
      </ul>
      {!matches.length && (
        <p className="muted repo-note">
          {typed ? "No folders match." : `Every folder in ${options.location} is already one of this project's project contexts.`}
        </p>
      )}
    </>
  );
}

// "Add project context" on the phone, where the Mac's folder picker cannot open: every folder inside the folders location set
// in Settings is listed at once, and typing filters them. Folders already among the project's project contexts are left out.
export function FolderDialog({
  projectContexts,
  onAdd,
  onClose,
}: {
  projectContexts: Folder[];
  onAdd: (path: string) => Promise<string | null>;
  onClose: () => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [options, setOptions] = useState<FolderOptions | null>(null);
  const { adding, error, setError, add } = useAddThenClose(onAdd, dialog);
  useRestoreFocus();
  // On a phone, focus in the field would bring the keyboard up over the list, so the dialog takes it instead.
  const [phone] = useState(() => matchMedia("(max-width: 700px)").matches);

  useEffect(() => {
    dialog.current?.showModal();
    dialog.current?.focus();
    invoke<FolderOptions>("folder_options").then(setOptions, (e) => setError(String(e)));
  }, [setError]);

  function pick(path: string) {
    if (adding) return;
    setError(null);
    add(path);
  }

  return (
    <dialog
      ref={dialog}
      // Focusable, so the phone can put focus on the dialog instead of the field.
      tabIndex={-1}
      className="connect"
      aria-labelledby="folder-title"
      aria-describedby="folder-location"
      onClose={onClose}
      // Escape waits for the folder to be added, so its result is not lost.
      onCancel={(e) => adding && e.preventDefault()}
    >
      <h2 id="folder-title">Add project context</h2>
      <FolderLocation options={options} error={error} />
      {options &&
        (options.folders.length > 0 ? (
          <FolderPicker options={options} projectContexts={projectContexts} adding={adding} phone={phone} onPick={pick} />
        ) : (
          <p className="muted">No folders in {options.location}.</p>
        ))}
      {error && <p className="error">{error}</p>}
      <div className="settings-row settings-actions">
        <CancelButton dialog={dialog} disabled={adding} />
      </div>
    </dialog>
  );
}

// The Important files +: starts at the project's contexts, and steps into folders until a file is picked. Built in
// the page, not the Mac's file picker, so the phone can use it too. The Mac hides what git ignores and dot-folders.
export function FileDialog({ project, onAdd, onClose }: { project: Project; onAdd: (path: string) => Promise<string | null>; onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  // null at the list of contexts.
  const [dir, setDir] = useState<string | null>(null);
  const loaded = useDir(project.id, dir);
  const entries = dir === null ? project.project_contexts.map((f) => ({ name: baseName(f.path), path: f.path, dir: true })) : Array.isArray(loaded) ? loaded : null;
  const [adding, setAdding] = useState(false);
  // Adding's error; cleared on moving to another folder, like the folder's own.
  const [addError, setAddError] = useState<string | null>(null);
  const error = addError ?? (typeof loaded === "string" ? loaded : null);
  const [before] = useState(() => document.activeElement as HTMLElement | null);

  useEffect(() => {
    dialog.current?.showModal();
    dialog.current?.focus();
    return () => void (before?.isConnected && before.focus());
  }, [before]);

  useEffect(() => setAddError(null), [dir]);

  async function pick(e: DirEntry) {
    if (e.dir) return setDir(e.path);
    if (adding) return;
    setAdding(true);
    setAddError(null);
    const err = await onAdd(e.path);
    if (!err) return dialog.current?.close();
    setAddError(err);
    setAdding(false);
  }

  // Up past a context goes back to the list of contexts.
  function up() {
    const parent = dir?.replace(/\/[^/]*$/, "") || "/";
    setDir(project.project_contexts.some((f) => parent === f.path || parent.startsWith(`${f.path}/`)) ? parent : null);
  }

  return (
    <dialog
      ref={dialog}
      tabIndex={-1}
      className="connect"
      aria-labelledby="file-title"
      aria-describedby="file-location"
      onClose={onClose}
      onCancel={(e) => adding && e.preventDefault()}
    >
      <h2 id="file-title">Add an important file</h2>
      <p id="file-location" className="muted repo-note">
        {dir ?? "Project context"}
      </p>
      {dir !== null && (
        <button type="button" className="close" disabled={adding} onClick={up}>
          Up
        </button>
      )}
      {entries && entries.length > 0 && (
        <ul aria-label={dir === null ? "Project context" : "Files and folders"} className="repo-options folder-options file-options">
          {entries.map((e) => (
            <li key={e.path}>
              <button type="button" disabled={adding} onClick={() => pick(e)}>
                {e.dir ? `${e.name}/` : e.name}
              </button>
            </li>
          ))}
        </ul>
      )}
      {entries && !entries.length && <p className="muted">{dir === null ? "This project's context has no folders yet." : "Nothing to show in this folder."}</p>}
      {!entries && !error && <p className="muted">Loading…</p>}
      {error && <p className="error">{error}</p>}
      <div className="settings-row settings-actions">
        <button type="button" className="close" disabled={adding} onClick={() => dialog.current?.close()}>
          Cancel
        </button>
      </div>
    </dialog>
  );
}

// Starts a cloud session in one of the project's folders, or the home folder if it has none: mainly to resume an existing cloud session
// here with `claude --teleport` from its claude.ai/code link (a bare session ID also works), or `claude --cloud` for a new one from a task description.
export function CloudDialog({
  project,
  projectContexts,
  onStart,
  onClose,
}: {
  project: string;
  projectContexts: Folder[];
  onStart: (path: string, text: string) => Promise<string | null>;
  onClose: () => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const input = useRef<HTMLInputElement>(null);
  const [text, setText] = useDraft(project, "cloud");
  const [path, setPath] = useState(projectContexts[0]?.path ?? "");
  const [starting, setStarting] = useState(false);
  const [error, setError] = useState<string | null>(null);

  // showModal would focus the link above the field; put focus in the field instead.
  useEffect(() => {
    dialog.current?.showModal();
    input.current?.focus();
  }, []);

  async function start(e: FormEvent) {
    e.preventDefault();
    if (!text.trim() || starting) return;
    setStarting(true);
    const err = await onStart(path, text.trim());
    if (!err) return setText(""), dialog.current?.close();
    setError(err);
    setStarting(false);
  }

  return (
    <dialog ref={dialog} className="connect" aria-labelledby="cloud-title" onClose={onClose}>
      <h2 id="cloud-title">Add Claude cloud session</h2>
      <form onSubmit={start}>
        <p className="muted">
          Open{" "}
          <a
            href="https://claude.ai/code"
            onClick={(e) => (e.preventDefault(), invoke("open_url", { url: "https://claude.ai/code" }))}
          >
            your cloud sessions
          </a>
          , open the one you want, and paste its address here.
        </p>
        <label className="repo-label" htmlFor="cloud-input">
          Session address
        </label>
        <input
          ref={input}
          id="cloud-input"
          placeholder="https://claude.ai/code/session_…"
          autoComplete="off"
          spellCheck={false}
          readOnly={starting}
          value={text}
          onChange={(e) => setText(e.target.value)}
          aria-invalid={error ? true : undefined}
          aria-describedby={error ? "cloud-hint cloud-error" : "cloud-hint"}
        />
        <p id="cloud-hint" className="muted">
          Or type a task to start a new cloud session.
        </p>
        {projectContexts.length > 1 && (
          <div className="settings-row">
            <label>
              Run in{" "}
              <select value={path} disabled={starting} onChange={(e) => setPath(e.target.value)}>
                {projectContexts.map((f) => (
                  <option key={f.path} value={f.path}>
                    {baseName(f.path)}
                  </option>
                ))}
              </select>
            </label>
          </div>
        )}
        {error && (
          <p id="cloud-error" className="error">
            {error}
          </p>
        )}
        <div className="settings-row settings-actions">
          <button type="button" className="close" disabled={starting} onClick={() => dialog.current?.close()}>
            Cancel
          </button>
          <button className="close" disabled={!text.trim() || starting} data-primary>
            {starting ? "Starting…" : "Start"}
          </button>
        </div>
      </form>
    </dialog>
  );
}

// The account choice that means Automatic; accounts::AUTO in Rust.
export const AUTO = "@auto";
// `account` is AUTO, "" for the main login, or a saved account's name; `accounts` are the saved ones to choose from.
type ProjectSettings = { instructions: string; account: string; accounts: Account[]; dependabotPrs: boolean; dependabotOverrides: Record<string, boolean> };

// The queue item that asks a worker to move a project's instructions into its repository's CLAUDE.md.
const moveToClaudeMdPrompt = (path: string, text: string) => `Please add the standing instructions below to the CLAUDE.md at the root of the repository in ${path}. Create CLAUDE.md if it does not exist.

Background: the user wrote these instructions in the Harness app, which until now added them to the startup rules of every Claude Code session it started in this project, so you may recognise them from your own rules. They are not in CLAUDE.md yet. The app has now removed them from its settings, so CLAUDE.md will be the only place they live.

- Put each instruction where it fits in the file's existing sections instead of appending everything at the end. Keep the user's wording unless it must change to fit.
- Leave out anything CLAUDE.md already says.
- Work as you normally do: make the change on a new branch, open a pull request, and leave the merge to the user.

The instructions are everything between the BEGIN and END lines:

----- BEGIN INSTRUCTIONS -----
${text}
----- END INSTRUCTIONS -----`;

// `onAccount` stores a changed account, `onDependabotPrs` a changed Dependabot switch or per-folder choice.
export function ProjectSettingsDialog({
  project,
  busy,
  onAccount,
  onDependabotPrs,
  onClose,
}: {
  project: Project;
  // The account or Dependabot change is saving, so their controls are disabled until it ends.
  busy: boolean;
  onAccount: (account: string) => Promise<void>;
  onDependabotPrs: (on: boolean, overrides: Record<string, boolean>) => Promise<void>;
  onClose: () => void;
}) {
  const [choice, setChoice] = useState<string | null>(null);
  const [moving, setMoving] = useState(false);
  const [moveError, setMoveError] = useState<string | null>(null);
  const [moved, setMoved] = useState(false);
  const target = project.project_contexts.find((f) => f.path === choice) ?? project.project_contexts[0];

  async function move(settings: ProjectSettings, setSettings: (s: ProjectSettings) => void) {
    if (!target) return;
    setMoving(true);
    setMoveError(null);
    setMoved(false);
    try {
      await invoke("add_queue_item", { project: project.id, text: moveToClaudeMdPrompt(target.path, settings.instructions), images: [] });
    } catch (e) {
      setMoveError(String(e));
      setMoving(false);
      return;
    }
    setMoved(true);
    setSettings({ ...settings, instructions: "" });
    try {
      await invoke("save_project_settings", { id: project.id, instructions: "" });
    } catch (e) {
      setMoveError(`Added to the queue, but clearing the saved instructions failed: ${e}`);
    }
    setMoving(false);
  }

  return (
    <SettingsForm
      title={`${project.name} settings`}
      load={() =>
        Promise.all([
          invoke<{ instructions: string }>("get_project_settings", { id: project.id }),
          invoke<Account[]>("list_claude_accounts"),
        ]).then(([s, accounts]) => ({ ...s, account: project.automatic ? AUTO : project.account ?? "", accounts, dependabotPrs: project.dependabot_prs, dependabotOverrides: project.dependabot_overrides }))
      }
      save={async (s) => {
        await invoke("save_project_settings", { id: project.id, instructions: s.instructions });
        if (s.account !== (project.automatic ? AUTO : project.account ?? "")) await onAccount(s.account);
        const sameOverrides = (a: Record<string, boolean>, b: Record<string, boolean>) =>
          Object.keys(a).length === Object.keys(b).length && Object.keys(a).every((k) => a[k] === b[k]);
        if (s.dependabotPrs !== project.dependabot_prs || !sameOverrides(s.dependabotOverrides, project.dependabot_overrides))
          await onDependabotPrs(s.dependabotPrs, s.dependabotOverrides);
      }}
      onClose={onClose}
      actions={(settings, setSettings) => (
        <span className="settings-move">
          {project.project_contexts.length > 1 && (
            <select aria-label="Folder whose CLAUDE.md gets the text" value={target?.path} onChange={(e) => setChoice(e.target.value)}>
              {project.project_contexts.map((o) => (
                <option key={o.path} value={o.path}>
                  {baseName(o.path)}
                </option>
              ))}
            </select>
          )}
          <button
            className="close"
            disabled={!target || !settings?.instructions.trim() || moving}
            onClick={() => settings && move(settings, setSettings)}
          >
            {moving ? "Adding…" : "Move to CLAUDE.md"}
          </button>
        </span>
      )}
    >
      {(settings, setSettings) => (
        <>
          <h3 id="instructions-title">Project-specific instructions</h3>
          <p id="instructions-help" className="muted">
            These instructions are given to every agent Harness starts in this project, after the app-wide rules.
          </p>
          <p id="instructions-running" className="muted">
            Agents that are already running keep the instructions they were started with.
          </p>
          <DictatedTextarea
            aria-labelledby="instructions-title"
            aria-describedby="instructions-help instructions-running"
            spellCheck={false}
            // Read-only, not disabled, while loading, so showModal still puts focus here.
            readOnly={!settings}
            value={settings?.instructions ?? ""}
            onValue={(instructions) => settings && setSettings({ ...settings, instructions })}
          />
          {project.project_contexts.length === 0 && <p className="muted">Add a folder to this project to move the text.</p>}
          <p className="muted" role="status">
            {moved && "Added to the queue. Its agent will open a pull request that adds this to CLAUDE.md."}
          </p>
          {moveError && <p className="error">{moveError}</p>}
          <div className="settings-row">
            <label>
              Account{" "}
              <select
                aria-describedby="account-help"
                disabled={!settings || busy}
                value={settings?.account ?? ""}
                onChange={(e) => settings && setSettings({ ...settings, account: e.target.value })}
              >
                <option value={AUTO}>Automatic</option>
                <option value="">Main login</option>
                {settings?.accounts.map((a) => (
                  <option key={a.name} value={a.name}>
                    {a.kind === "deepseek" ? `${a.name} (DeepSeek: queue workers only)` : a.name}
                  </option>
                ))}
              </select>
            </label>
          </div>
          {settings && settings.account !== AUTO && (
            <p className="muted" role="status">
              This project will always use {settings.account || "Main login"} and never switch to a backup account when it
              reaches its usage limit.
            </p>
          )}
          <p id="account-help" className="muted">
            Automatic starts sessions on the first account with usage left and moves to the next when one reaches its
            limit; the project's menu turns it on or off too. Agents already running keep their account; the ones started
            after saving use the new one. Sessions on an added account cannot use Remote Control or the claude.ai connectors.
          </p>
          <div className="settings-row">
            <label>
              <input
                type="checkbox"
                aria-describedby="dependabot-help"
                disabled={!settings || busy}
                checked={settings?.dependabotPrs ?? true}
                onChange={(e) => settings && setSettings({ ...settings, dependabotPrs: e.target.checked })}
              />{" "}
              Show Dependabot pull requests
            </label>
          </div>
          {project.project_contexts.length > 1 &&
            project.project_contexts.map((f) => {
              const own = settings?.dependabotOverrides[f.path];
              return (
                <div className="settings-row" key={f.path}>
                  <label title={f.path}>
                    {baseName(f.path)}{" "}
                    <select
                      aria-describedby="dependabot-help"
                      disabled={!settings || busy}
                      value={own === undefined ? "" : own ? "show" : "hide"}
                      onChange={(e) => {
                        if (!settings) return;
                        const { [f.path]: _, ...rest } = settings.dependabotOverrides;
                        const v = e.target.value;
                        setSettings({ ...settings, dependabotOverrides: v ? { ...rest, [f.path]: v === "show" } : rest });
                      }}
                    >
                      <option value="">Use project setting</option>
                      <option value="show">Show</option>
                      <option value="hide">Hide</option>
                    </select>
                  </label>
                </div>
              );
            })}
          <p id="dependabot-help" className="muted">
            Lists Dependabot's pull requests with yours and the ones you review, and counts them beside the project's name
            when they are ready to merge.
            {project.project_contexts.length > 1 && " Each repository follows the checkbox unless you choose Show or Hide for it."}
          </p>
        </>
      )}
    </SettingsForm>
  );
}

// Confirms deleting a project. Cancel comes first, so it has the focus and Enter on opening does not delete.
export function DeleteDialog({ project, onDelete, onClose }: { project: Project; onDelete: () => Promise<string | null>; onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [deleting, setDeleting] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const folders = project.project_contexts.map((f) => f.path);

  useEffect(() => dialog.current?.showModal(), []);

  // On success the parent closes the dialog by unmounting it.
  async function remove() {
    setDeleting(true);
    setError(await onDelete());
    setDeleting(false);
  }

  return (
    <dialog
      ref={dialog}
      className="connect"
      aria-labelledby="delete-title"
      onClose={onClose}
      onCancel={(e) => deleting && e.preventDefault()}
    >
      <h2 id="delete-title">Delete {project.name}?</h2>
      <p>
        This removes the project from Harness and cannot be undone. Archive hides a project and lets you restore it
        later.
      </p>
      <p>
        Its folders and repositories stay on disk, including any repository Harness cloned for it. Nothing in them is
        deleted.
      </p>
      {folders.length > 0 && folders.length <= 5 && (
        <ul className="list delete-folders">
          {folders.map((f) => (
            <li key={f} className="muted">
              {f}
            </li>
          ))}
        </ul>
      )}
      {folders.length > 5 && <p className="muted">The project has {folders.length} folders.</p>}
      <p>Sessions that are running keep running in tmux, but no longer appear in Harness.</p>
      {error && <p className="error">{error}</p>}
      <div className="settings-row settings-actions">
        <button type="button" className="close" disabled={deleting} onClick={() => dialog.current?.close()}>
          Cancel
        </button>
        <button type="button" className="close" disabled={deleting} data-primary onClick={remove}>
          {deleting ? "Deleting…" : "Delete project"}
        </button>
      </div>
    </dialog>
  );
}

export function ArchiveDialog({ project, onArchive, onClose }: { project: Project; onArchive: () => Promise<string | null>; onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [archiving, setArchiving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => dialog.current?.showModal(), []);

  // On success the parent closes the dialog by unmounting it.
  async function archive() {
    setArchiving(true);
    setError(await onArchive());
    setArchiving(false);
  }

  return (
    <dialog
      ref={dialog}
      className="connect"
      aria-labelledby="archive-title"
      onClose={onClose}
      onCancel={(e) => archiving && e.preventDefault()}
    >
      <h2 id="archive-title">Archive {project.name}?</h2>
      <p>
        This stops the project's queue workers, its conversations and its cloud sessions. Any work they are doing is
        interrupted.
      </p>
      <p>Unarchiving brings the project back with its queue.</p>
      {error && <p className="error">{error}</p>}
      <div className="settings-row settings-actions">
        <button type="button" className="close" disabled={archiving} onClick={() => dialog.current?.close()}>
          Cancel
        </button>
        <button type="button" className="close" disabled={archiving} data-primary onClick={archive}>
          {archiving ? "Archiving…" : "Archive"}
        </button>
      </div>
    </dialog>
  );
}

// One person in the Invite dialog: name, login and the device they used last or when they were last seen, whether
// they are online, and the button that invites them or takes the invite back.
function PersonRow({ person, busy, onClick }: { person: Person; busy: boolean; onClick: () => void }) {
  const detail = [person.login, lastSeen(person) ?? person.device].filter(Boolean).join(" · ");
  return (
    <li className="settings-row person">
      <span>
        <span>{person.name}</span>
        <span className="muted">{detail}</span>
      </span>
      <span className={person.online ? "presence online" : "presence muted"}>{person.online ? "Online" : "Offline"}</span>
      <button type="button" className="close" disabled={busy} aria-label={`${person.invited ? "Remove" : "Invite"} ${person.name}`} onClick={onClick}>
        {person.invited ? "Remove" : "Invite"}
      </button>
    </li>
  );
}

// Lets the owner invite people on the tailnet to `chat`, and take the invite back. Each change applies at once.
export function InviteDialog({ chat, onClose }: { chat: ChatInfo; onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [people, setPeople] = useState<Person[] | null>(null);
  const [query, setQuery] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const load = () => invoke<Person[]>("tailnet_people", { chat: chat.id }).then(setPeople, (e) => (setPeople([]), setError(String(e))));
  useEffect(() => {
    dialog.current?.showModal();
    load();
  }, []);

  async function change(call: Promise<unknown>) {
    setBusy(true);
    try {
      await call;
      setError(null);
      await load();
    } catch (e) {
      setError(String(e));
    }
    setBusy(false);
  }
  const invite = (list: Person[]) => change(invoke("invite_people", { chat: chat.id, people: list.map(({ login, name }) => ({ login, name })) }));
  const remove = (p: Person) => change(invoke("remove_invite", { chat: chat.id, login: p.login }));

  const invited = (people ?? []).filter((p) => p.invited);
  const others = matching((people ?? []).filter((p) => !p.invited), query);
  return (
    <dialog ref={dialog} className="connect invite" aria-labelledby="invite-title" onClose={onClose}>
      <h2 id="invite-title">Invite people to {chat.title}</h2>
      {chat.all ? (
        <p className="invite-all-warning" role="note">
          This chat's context is All: everyone you invite can read every project in Harness, including projects you
          add later. They can ask the chat's Claude; only you can message the Claude sessions in a project.
        </p>
      ) : (
        <p>
          People on your Tailscale network. Everyone you invite joins this chat and can read the projects in it, and
          nothing else in Harness. They can ask the chat's Claude; only you can message the Claude sessions in a project.
        </p>
      )}
      <h3>Invited · read access</h3>
      {invited.length ? (
        <ul className="list">
          {invited.map((p) => (
            <PersonRow key={p.login} person={p} busy={busy} onClick={() => remove(p)} />
          ))}
        </ul>
      ) : (
        <p className="muted">{people ? "Nobody yet." : "Asking Tailscale…"}</p>
      )}
      <div className="settings-row invite-search">
        <input type="search" aria-label="Add someone" placeholder="Add someone: name or email" value={query} onChange={(e) => setQuery(e.target.value)} />
        {others.length > 1 && query.trim() && (
          <button type="button" className="close" disabled={busy} onClick={() => invite(others)}>
            Invite all {others.length}
          </button>
        )}
      </div>
      {people && (
        <ul className="list">
          {others.map((p) => (
            <PersonRow key={p.login} person={p} busy={busy} onClick={() => invite([p])} />
          ))}
          {!others.length && <li className="muted">{query.trim() ? `Nobody on the network matches “${query.trim()}”.` : "Everyone on the network is invited."}</li>}
        </ul>
      )}
      {error && <p className="error">{error}</p>}
      <p className="muted">
        Tailscale tells Harness who each connection belongs to, so there's no link or token to send. Devices with no
        signed-in person, such as servers, can't be invited.
      </p>
      <div className="settings-row settings-actions">
        <button type="button" className="close" data-primary onClick={() => dialog.current?.close()}>
          Done
        </button>
      </div>
    </dialog>
  );
}

// Picks the projects a chat is about: for `chat`, changing its projects; with no chat, starting one with a title.
// `start`: the projects ticked on opening, and `startAll` whether All is: every project in Harness, including ones
// added later. The chat's Claude, and the people invited to it, read only these projects.
export function ChatContextDialog({ chat, projects, start, startAll, onDone, onClose }: { chat: ChatInfo | null; projects: ChatProject[]; start: string[]; startAll: boolean; onDone: (chat: ChatInfo) => void; onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [title, setTitle] = useState("");
  const [all, setAll] = useState(startAll);
  const [picked, setPicked] = useState(start);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => dialog.current?.showModal(), []);
  // Kept in the order the projects are listed.
  const toggle = (id: string, on: boolean) => setPicked(projects.map((p) => p.id).filter((p) => (p === id ? on : picked.includes(p))));
  async function save(e: FormEvent) {
    e.preventDefault();
    setBusy(true);
    try {
      const done = await (chat ? invoke<ChatInfo>("set_chat_context", { chat: chat.id, all, projects: picked }) : invoke<ChatInfo>("new_chat", { title, all, projects: picked }));
      onDone(done);
      dialog.current?.close();
    } catch (e) {
      setError(String(e));
      setBusy(false);
    }
  }
  return (
    <dialog ref={dialog} className="connect" aria-labelledby="chat-context-title" onClose={onClose}>
      <form onSubmit={save}>
        <h2 id="chat-context-title">{chat ? `Projects in ${chat.title}` : "New chat"}</h2>
        <p>This chat's Claude, and the people you invite to it, read only the projects you pick here.</p>
        {!chat && (
          <div className="settings-row">
            <input aria-label="Title" placeholder="Title (optional)" value={title} onChange={(e) => setTitle(e.target.value)} />
          </div>
        )}
        <label className="chat-context-all">
          <input type="checkbox" checked={all} onChange={(e) => setAll(e.target.checked)} /> All projects, including ones added later
        </label>
        <ul className="list chat-context-list">
          {projects.map((p) => (
            <li key={p.id}>
              <label>
                <input type="checkbox" disabled={all} checked={all || picked.includes(p.id)} onChange={(e) => toggle(p.id, e.target.checked)} /> {p.name}
              </label>
            </li>
          ))}
          {!projects.length && <li className="muted">No projects yet.</li>}
        </ul>
        {error && <p className="error">{error}</p>}
        <div className="settings-row settings-actions">
          <button type="button" className="close" disabled={busy} onClick={() => dialog.current?.close()}>
            Cancel
          </button>
          <button className="close" data-primary disabled={busy}>
            {chat ? "Save" : "Start chat"}
          </button>
        </div>
      </form>
    </dialog>
  );
}

// "iOS · signed in to Tailscale as will@x.com · 100.88.14.2"
const deviceDetail = (r: DeviceRequest) => [r.device.os, `signed in to Tailscale as ${r.device.login}`, r.ip].filter(Boolean).join(" · ");

const day = (at: string) => new Date(at.replace(" ", "T") + "Z").toLocaleDateString(undefined, { day: "numeric", month: "short" });

// Asks the owner whether a device signed in as them, but not paired with the token, may read Harness. Lists their
// devices that already have access, each with Remove.
export function NewDeviceDialog({
  request,
  devices,
  me,
  onDone,
  onClose,
}: {
  request: DeviceRequest;
  devices: Devices;
  me: Whoami;
  onDone: () => void;
  onClose: () => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => dialog.current?.showModal(), []);

  async function run(command: string, args: Record<string, unknown>, close: boolean) {
    setBusy(true);
    try {
      await invoke(command, args);
      setError(null);
      onDone();
      if (close) dialog.current?.close();
    } catch (e) {
      setError(String(e));
    }
    setBusy(false);
  }
  const answer = (access: "read" | "refused") => run("decide_device", { id: request.device.id, access }, true);
  const remove = (id: string) => run("remove_device", { id }, false);

  const reading = devices.requests.filter((r) => r.access === "read");
  return (
    <dialog ref={dialog} className="connect new-device" aria-labelledby="new-device-title" onClose={onClose} onCancel={(e) => busy && e.preventDefault()}>
      <h2 id="new-device-title">A new device wants read access</h2>
      <div className="device-box">
        <strong>{request.device.name}</strong>
        <span className="muted">{deviceDetail(request)}</span>
      </div>
      <p>
        Read access lets this device see all of Harness and join the chat. It can't message Claude, change the queue or
        type in terminals. Full access is only for devices paired at this Mac with Pair phone.
      </p>
      <h3>Your devices</h3>
      <ul className="list">
        <li className="settings-row person">
          <span>
            <span>This Mac</span>
            <span className="muted">{[me.mac, "full access"].filter(Boolean).join(" · ")}</span>
          </span>
        </li>
        {devices.paired.map((p) => (
          <li key={p.device.id} className="settings-row person">
            <span>
              <span>{p.device.name}</span>
              <span className="muted">paired {day(p.paired_at)} · full access</span>
            </span>
            <button type="button" className="close" disabled={busy} aria-label={`Remove ${p.device.name}`} onClick={() => remove(p.device.id)}>
              Remove
            </button>
          </li>
        ))}
        {reading.map((r) => (
          <li key={r.device.id} className="settings-row person">
            <span>
              <span>{r.device.name}</span>
              <span className="muted">allowed {day(r.asked_at)} · read access</span>
            </span>
            <button type="button" className="close" disabled={busy} aria-label={`Remove ${r.device.name}`} onClick={() => remove(r.device.id)}>
              Remove
            </button>
          </li>
        ))}
      </ul>
      {error && <p className="error">{error}</p>}
      <div className="settings-row settings-actions">
        <button type="button" className="close" disabled={busy} onClick={() => answer("refused")}>
          Refuse
        </button>
        <button type="button" className="close" disabled={busy} data-primary onClick={() => answer("read")}>
          Allow read access
        </button>
      </div>
    </dialog>
  );
}

// On the owner's own windows, shows NewDeviceDialog while one of their devices waits for an answer. Closing the
// dialog without answering leaves that device waiting, unasked again until the window reloads.
export function DevicePrompt({ me }: { me: Whoami }) {
  const { devices, reload } = useDevices(me.access === "full");
  const [closed, setClosed] = useState<string[]>([]);
  const request = asking(devices, closed);
  if (!request) return null;
  return <NewDeviceDialog key={request.device.id} request={request} devices={devices} me={me} onDone={reload} onClose={() => setClosed((c) => [...c, request.device.id])} />;
}
