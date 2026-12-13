import { useCallback, useEffect, useLayoutEffect, useRef, useState, useSyncExternalStore, type CSSProperties, type FormEvent, type ReactNode } from "react";
import { invoke, isRemote, poll, shown } from "./transport";
import { pickSoleTarget } from "./waiting";
import { createPortal } from "react-dom";
import { type Cold, coldAsk, coldListeners, coldNote, collapsedError, focusMessageBox, itemTitle, type Persona, phoneLayout, type Project, type PullRequest, QUEUE_BREAKS, type QueueItem, type Row, SadPanda, type Session, type SetupCheck, SIDEBAR_BREAKS, showsDependabot, subscribeCollapsed, useRefocus, type View, workPersonas } from "./util";
import { PlusIcon, QrIcon, QueueIcon, SidebarIcon, TalkIcon } from "./icons";
import { SessionTerminal } from "./terminal";
import { DiffView } from "./diff";
import { AssistantView, LogView } from "./log";
import { AccountUsageRows, Updates } from "./about";
import { BreakAlert, HandsOnTime, NewPluginAlert, type Settings, SettingsDialog, Setup } from "./settings";
import { PairPhoneDialog, PhoneWelcome } from "./phone";
import { MetricsPane } from "./metrics";
import { ArchiveItemDialog, BriefView, DeleteItemDialog, NewItemDialog, QueueColumn, TALK_HINT } from "./queue";
import { ArchiveDialog, CloudDialog, ConnectDialog, DeleteDialog, FileDialog, FolderDialog, ProjectSettingsDialog, RepoDialog } from "./dialogs";
import { ArtifactView, FileView } from "./files";
import { NameField, ProjectRow } from "./project";
import { type Open, readOpen, useQueueState } from "./app/useQueueState";
import { queueLayout, usePhoneDrawers } from "./app/usePhoneDrawers";
import { useSessions } from "./app/useSessions";
import { useProjectDrag } from "./app/useProjectDrag";
import { useWaiting } from "./app/useWaiting";
import { type Swept, usePrSweep } from "./app/usePrSweep";
import { useNotificationTargets } from "./app/useNotificationTargets";

// The faded line under a project's name, short, and the full sentence for its tooltip: its fixed account; none on
// Automatic or the main login.
function accountTag(project: Project): [string, string] | null {
  return !project.automatic && project.account ? [project.account, `On the Claude account ${project.account}`] : null;
}
// Cancel comes first, so Enter on opening does not send.
function ColdDialog() {
  const [, render] = useState(0);
  useEffect(() => {
    const l = () => render((n) => n + 1);
    coldListeners.add(l);
    return () => void coldListeners.delete(l);
  }, []);
  const ask = coldAsk;
  return ask && <ColdWarning key={ask.id} cold={ask.cold} answer={ask.answer} />;
}
function ColdWarning({ cold, answer }: { cold: Cold; answer: (send: boolean) => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const send = useRef(false);
  useEffect(() => dialog.current?.showModal(), []);
  return (
    <dialog ref={dialog} className="connect" aria-labelledby="cold-title" aria-describedby="cold-text" onClose={() => answer(send.current)}>
      <h2 id="cold-title">Send to an idle session?</h2>
      <p id="cold-text">
        {coldNote(cold)} Claude keeps a session's context ready for one hour; after that the whole context is sent and
        paid for again.
      </p>
      <p>Send anyway, or cancel and keep your text.</p>
      <div className="settings-row settings-actions">
        <button type="button" className="close" onClick={() => dialog.current?.close()}>
          Cancel
        </button>
        <button type="button" className="close" data-primary onClick={() => ((send.current = true), dialog.current?.close())}>
          Send anyway
        </button>
      </div>
    </dialog>
  );
}

// A secret an agent asked for with `harness secret request` (src-tauri/src/secrets.rs). The value goes to the Mac and
// into a file only; it is never shown, and the field is cleared once it is sent.
type SecretRequest = { id: string; name: string; reason: string };
function SecretDialog() {
  const [requests, setRequests] = useState<SecretRequest[]>([]);
  const [saved, setSaved] = useState(false);
  useEffect(() => {
    const load = () => poll<SecretRequest[]>("secret_requests").then(setRequests, () => {});
    load();
    const timer = setInterval(load, 2000);
    return () => clearInterval(timer);
  }, []);
  const first = requests[0];
  if (saved) return <SecretSaved onClose={() => setSaved(false)} />;
  return first ? (
    <SecretPaste
      key={first.id}
      request={first}
      onDone={(sent) => {
        setRequests((r) => r.filter((x) => x.id !== first.id));
        if (sent && isRemote) setSaved(true);
      }}
    />
  ) : null;
}
function SecretPaste({ request, onDone }: { request: SecretRequest; onDone: (sent: boolean) => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const value = useRef<HTMLInputElement>(null);
  const sent = useRef(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => dialog.current?.showModal(), []);
  async function save(e: FormEvent) {
    e.preventDefault();
    setBusy(true);
    setError(null);
    try {
      await invoke("save_secret", { id: request.id, value: value.current?.value ?? "" });
      sent.current = true;
      dialog.current?.close();
    } catch (err) {
      setError(String(err));
    }
    if (value.current) value.current.value = "";
    setBusy(false);
  }
  return (
    <dialog
      ref={dialog}
      className="connect"
      aria-labelledby="secret-title"
      onClose={() => {
        if (!sent.current) invoke("cancel_secret", { id: request.id }).catch(() => {});
        onDone(sent.current);
      }}
    >
      <h2 id="secret-title">An agent needs a secret: {request.name}</h2>
      <p>{request.reason}</p>
      <p className="muted">
        Harness saves it to a file on the Mac that only your user can read, gives the agent only the file's path, and
        deletes the file within 10 minutes. It never appears in the chat.
      </p>
      <form className="settings-row accounts-form" onSubmit={save}>
        <input ref={value} type="password" aria-label="Secret" placeholder="Paste the secret" autoComplete="off" spellCheck={false} autoFocus />
        <button className="close" type="submit" disabled={busy} data-primary>
          Save
        </button>
        <button type="button" className="close" disabled={busy} onClick={() => dialog.current?.close()}>
          Cancel
        </button>
      </form>
      {error && <p className="error">{error}</p>}
    </dialog>
  );
}
function SecretSaved({ onClose }: { onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => dialog.current?.showModal(), []);
  return (
    <dialog ref={dialog} className="connect" aria-labelledby="secret-saved-title" onClose={onClose}>
      <h2 id="secret-saved-title">Secret sent to the Mac</h2>
      <p>Now clear it from this phone's clipboard: copy some other text, so the secret is not pasted somewhere by mistake.</p>
      <div className="settings-row settings-actions">
        <button type="button" className="close" data-primary onClick={() => dialog.current?.close()}>
          OK
        </button>
      </div>
    </dialog>
  );
}

// Ref callback that focuses its element the next time it mounts after arm(),
// so focus lands somewhere sensible when an inline field or menu closes.
// A drag handle on the edge between two panes; side says which side of the handle the resized pane is on.
// The pane's width is the pointer's distance from the window edge on that side. done runs when a drag or key press ends.
function ResizeHandle({ label, side, value, min, max, floor, set, done }: {
  label: string;
  side: "left" | "right";
  value: number;
  min: number;
  max: number;
  floor?: number; // a width the pointer holds above; an arrow key stepping down from it hides the pane (width 0)
  set: (width: number) => void;
  done?: () => void;
}) {
  const clamp = (w: number) => Math.min(max, Math.max(min, Math.round(w)));
  return (
    <div
      className={`resize-handle ${side}`}
      role="separator"
      aria-orientation="vertical"
      aria-label={label}
      aria-valuenow={value}
      aria-valuemin={min}
      aria-valuemax={max}
      tabIndex={0}
      onPointerDown={(e) => {
        e.preventDefault();
        e.currentTarget.setPointerCapture(e.pointerId);
        document.body.classList.add("resizing");
      }}
      onPointerMove={(e) =>
        e.currentTarget.hasPointerCapture(e.pointerId) && set(clamp(side === "left" ? e.clientX : innerWidth - e.clientX))
      }
      onLostPointerCapture={() => (document.body.classList.remove("resizing"), done?.())}
      onKeyDown={(e) => {
        const step = { ArrowRight: 10, ArrowLeft: -10 }[e.key];
        if (!step) return;
        e.preventDefault();
        const next = value + (side === "left" ? step : -step);
        set(floor !== undefined && next < floor ? 0 : clamp(next));
        done?.();
      }}
    />
  );
}
const isMac = navigator.platform.startsWith("Mac");
const SETTINGS_SHORTCUT = isMac ? "⌘," : "Ctrl+,";

// Ranges for every case-insensitive match of `query` in the page's visible text, skipping the find bar itself.
// shortcut: text inside xterm terminals is drawn on a canvas and is not found; covering it needs @xterm/addon-search,
// a new dependency, once terminal text needs finding.
function findRanges(query: string, bar: HTMLElement): Range[] {
  const q = query.toLowerCase();
  const ranges: Range[] = [];
  const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT, {
    acceptNode: (n) => {
      const el = n.parentElement;
      if (!el || bar.contains(el) || el.closest("script, style, .xterm-helpers, .xterm-accessibility")) return NodeFilter.FILTER_REJECT;
      return el.checkVisibility() ? NodeFilter.FILTER_ACCEPT : NodeFilter.FILTER_REJECT;
    },
  });
  for (let n = walker.nextNode(); n; n = walker.nextNode()) {
    const text = n.textContent!.toLowerCase();
    for (let i = text.indexOf(q); i >= 0; i = text.indexOf(q, i + q.length)) {
      const r = new Range();
      r.setStart(n, i);
      r.setEnd(n, i + q.length);
      ranges.push(r);
    }
  }
  return ranges;
}

// Cmd/Ctrl+F: highlights matching on-screen text in yellow with the CSS Custom Highlight API, which leaves the DOM alone.
// `focus` changes each time the shortcut is pressed, to focus the input again.
function FindBar({ focus, onClose }: { focus: number; onClose: () => void }) {
  const barRef = useRef<HTMLDivElement>(null);
  const inputRef = useRef<HTMLInputElement>(null);
  const [query, setQuery] = useState("");
  const [ranges, setRanges] = useState<Range[]>([]);
  const [current, setCurrent] = useState(-1);
  const highlight = useRef<Highlight | null>(null);
  // Empty the Highlight before removing it, so the yellow goes even if WebKit misses the removal alone.
  const clearMarks = () => {
    highlight.current?.clear();
    highlight.current = null;
    CSS.highlights.delete("find");
  };
  useEffect(() => {
    inputRef.current?.focus();
    inputRef.current?.select();
  }, [focus]);
  useEffect(() => {
    if (!query) {
      clearMarks();
      setRanges([]);
      return;
    }
    let stopped = false;
    const run = () => {
      if (stopped) return;
      clearMarks();
      const found = findRanges(query, barRef.current!);
      highlight.current = new Highlight(...found);
      CSS.highlights.set("find", highlight.current);
      setRanges(found);
    };
    run();
    // New transcript text arrives while the bar is open; find again once it settles.
    let timer = 0;
    const observer = new MutationObserver((records) => {
      // The bar's own count changing is not new text.
      if (records.every((r) => barRef.current?.contains(r.target))) return;
      clearTimeout(timer);
      timer = window.setTimeout(run, 150);
    });
    observer.observe(document.body, { childList: true, subtree: true, characterData: true });
    return () => {
      stopped = true;
      observer.disconnect();
      clearTimeout(timer);
    };
  }, [query]);
  useEffect(() => clearMarks, []);
  const step = (by: number) => {
    if (!ranges.length) return;
    const i = (current + by + ranges.length) % ranges.length;
    setCurrent(i);
    ranges[i].startContainer.parentElement?.scrollIntoView({ block: "center" });
  };
  return (
    <div ref={barRef} className="find-bar" role="search">
      <input
        ref={inputRef}
        aria-label="Find on screen"
        placeholder="Find on screen"
        value={query}
        onChange={(e) => (setQuery(e.target.value), setCurrent(-1))}
        onKeyDown={(e) => {
          if (e.key === "Escape") onClose();
          else if (e.key === "Enter") step(e.shiftKey ? -1 : 1);
        }}
      />
      <span className="muted" aria-live="polite">
        {query && (current >= 0 ? `${current + 1} of ${ranges.length}` : `${ranges.length} ${ranges.length === 1 ? "match" : "matches"}`)}
      </span>
      <button aria-label="Close find" onClick={onClose}>✕</button>
    </div>
  );
}

const QUALITY_HELP =
  "Production adds two rules for new work: keep pull request descriptions short and factual, and attach before and after screenshots of screen changes. Each pull request a queue item opens also gets a ticket of its own at the top of the queue that runs the code clean-up skill (deklonk) on the files it changed. That ticket's pull request merges into the first one's branch, and the first one cannot be merged until it has.";

// Prototype, the drawn switch, Production; the word for the state that is not chosen is muted.
function QualityLabel({ production }: { production: boolean }) {
  return (
    <>
      <span className={production ? "off" : undefined}>Prototype</span>
      <span className="switch" aria-hidden="true" />
      <span className={production ? undefined : "off"}>Production</span>
    </>
  );
}

// onTalk: opens the New chat dialog.
type AskProps = { onTalk: () => void; production: boolean; onToggleProduction: () => void };

// The selected project's name, its Chat button and the Production switch, over every view of the
// project (the phone layout hides all three for AskMenu).
function AskControls({ name, onTalk, production, onToggleProduction }: AskProps & { name: string }) {
  return (
    <div className="ask-bar" role="group" aria-label="Chat and production quality">
      <strong className="ask-project">{name}</strong>
      <button className="ask-open" title={TALK_HINT} onClick={onTalk}>
        Chat
      </button>
      <div className="quality-row">
        <button role="switch" className="quality-switch" aria-checked={production} aria-label="Production quality" aria-describedby="quality-help-bar" onClick={onToggleProduction}>
          <QualityLabel production={production} />
        </button>
        <button className="help" aria-label="What does this switch do?" aria-describedby="quality-help-bar">
          ?
        </button>
        <span id="quality-help-bar" role="tooltip" className="tip">
          {QUALITY_HELP}
        </span>
      </div>
    </div>
  );
}

// The phone layout's Production switch: a "⋯" button at the right of the top bar. The menu is portalled to the body, as the sticky top bar's stacking context sits under the terminal's layers.
function AskMenu({ production, onToggleProduction }: Pick<AskProps, "production" | "onToggleProduction">) {
  const [open, setOpen] = useState(false);
  const trigger = useRef<HTMLButtonElement>(null);
  const menu = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    if (!open) return;
    const r = trigger.current!.getBoundingClientRect();
    menu.current!.style.top = `${r.bottom}px`;
    menu.current!.style.right = `${window.innerWidth - r.right}px`;
    menu.current!.querySelector("button")?.focus();
  }, [open]);
  const close = () => {
    setOpen(false);
    trigger.current?.focus();
  };
  return (
    <>
      <button
        ref={trigger}
        className="ask-menu-button"
        aria-label="More"
        aria-haspopup="menu"
        aria-expanded={open}
        onClick={() => setOpen(true)}
      >
        ⋯
      </button>
      {open &&
        createPortal(
          <>
            <div className="menu-backdrop" onClick={close} />
            <div ref={menu} role="menu" aria-label="More" className="menu" onKeyDown={(e) => e.key === "Escape" && close()}>
              {/* Stays open on a flip, so the new state shows. */}
              <button role="menuitemcheckbox" className="quality-switch" aria-checked={production} aria-label="Production quality" aria-describedby="quality-help-menu" onClick={onToggleProduction}>
                <QualityLabel production={production} />
              </button>
              <p id="quality-help-menu" role="none" className="quality-note muted">
                {QUALITY_HELP}
              </p>
            </div>
          </>,
          document.body,
        )}
    </>
  );
}

// Where an older version kept the ids of the projects set to production quality, now in the database.
const PRODUCTION_QUALITY_KEY = "productionQuality";

function readIds(key: string): string[] {
  try {
    return JSON.parse(localStorage.getItem(key) ?? "[]");
  } catch {
    return [];
  }
}

// shortcut: lives in the webview's localStorage, not the database, so it does not follow the
// projects to another machine; move it into the projects table if that matters. A stale id needs no check: the selection is
// looked up in the project and session lists on every render, so it simply matches nothing.
const SELECTION_KEY = "selection";

// A pull request or file saved by an older version, without its folder, is dropped.
const readView = (v: any): View | null =>
  typeof v?.session === "string" && ((v.pr === undefined && v.file === undefined) || typeof v.cwd === "string") ? v : null;

function readSelection(): { project: string | null; view: View | null } {
  try {
    const s = JSON.parse(localStorage.getItem(SELECTION_KEY) ?? "null");
    return { project: typeof s?.project === "string" ? s.project : null, view: readView(s?.view) };
  } catch {
    return { project: null, view: null };
  }
}

export default function App() {
  const [projects, setProjects] = useState<Project[]>([]);
  // Each folder's open pull requests and working trees, as the sweep below last found them.
  const [swept, setSwept] = useState<Swept>({});
  // The open project's 5 s poll replaces the sweep's older list, so the sidebar counts what the project shows.
  const onPrs = useCallback(
    (cwd: string, prs: PullRequest[]) =>
      setSwept((s) => (JSON.stringify(s[cwd]?.prs) === JSON.stringify(prs) ? s : { ...s, [cwd]: { prs, worktrees: s[cwd]?.worktrees ?? [] } })),
    [],
  );
  const [saved] = useState(readSelection);
  const [wasOpen] = useState(readOpen);
  const [selectedId, setSelectedId] = useState<string | null>(saved.project);
  const [creating, setCreating] = useState(false);
  const [archivedOpen, setArchivedOpen] = useState(wasOpen.archived);
  // Close the Archived list on a press anywhere but the list and its toggle. Capture phase: a terminal stops its own events.
  useEffect(() => {
    if (!archivedOpen) return;
    const away = (e: PointerEvent) => {
      if (!(e.target as Element).closest?.("#archived-list, .archived .disclosure")) setArchivedOpen(false);
    };
    document.addEventListener("pointerdown", away, true);
    return () => document.removeEventListener("pointerdown", away, true);
  }, [archivedOpen]);
  const [loadError, setLoadError] = useState<string | null>(null);
  const collapsedFailed = useSyncExternalStore(subscribeCollapsed, () => collapsedError);
  const [unarchiveError, setUnarchiveError] = useState<{ id: string; message: string } | null>(null);
  const [addError, setAddError] = useState<{ id: string; message: string } | null>(null);
  // What the app is doing for a cloud session the user added, or why it stopped, under the project's row.
  const [cloudNote, setCloudNote] = useState<{ id: string; message: string; error?: true } | null>(null);
  const [sessions, setSessions] = useState<Session[]>([]);
  const [sessionsFetches, setSessionsFetches] = useState(0);
  // Calls answered, so overlapping calls (the 5 s poll and refreshes after actions) count as in flight until all answer.
  const [sessionsDone, setSessionsDone] = useState(0);
  const sessionsBusy = sessionsDone < sessionsFetches;
  const [tmuxSessions, setTmuxSessions] = useState<string[]>([]);
  // The project whose "Add repository…", Remote Control, cloud session, project settings or delete dialog is open.
  const [dialog, setDialog] = useState<Open["dialog"]>(wasOpen.dialog);
  const [settingsOpen, setSettingsOpen] = useState(wasOpen.settings);
  // 0 while the find bar is closed; otherwise counts Cmd/Ctrl+F presses.
  const [findFocus, setFindFocus] = useState(0);
  // First-start setup, Mac window only: the last check while something Harness needs is missing, and `done` once all
  // of it is found. Null when nothing was missing at start. Until it is done, the rest of the window is disabled.
  const [setup, setSetup] = useState<{ check: SetupCheck; done: boolean } | null>(null);
  const setupLocked = !!setup && !setup.done;
  // Settings put back by a reload close while setup holds the window, as Cmd+, does not open them then.
  useEffect(() => void (setupLocked && setSettingsOpen(false)), [setupLocked]);
  const setupLockedRef = useRef(setupLocked);
  setupLockedRef.current = setupLocked;
  useEffect(() => {
    if (isRemote) return;
    let stopped = false;
    let shown = false;
    let timer: ReturnType<typeof setTimeout> | undefined;
    // Each check after the last answered, every 2 seconds, while the setup page is up.
    const load = () =>
      invoke<SetupCheck>("setup_check").then(
        (check) => {
          if (stopped) return;
          const done = check.items.every((i) => i.found);
          if (done && !shown) return; // all found at start: no setup page, as before setup existed
          shown = true;
          setSetup({ check, done });
          if (done) return void invoke("end_setup").catch(() => {});
          timer = setTimeout(load, 2000);
        },
        () => !stopped && (timer = setTimeout(load, 2000)),
      );
    load();
    return () => {
      stopped = true;
      clearTimeout(timer);
    };
  }, []);
  const [pairOpen, setPairOpen] = useState(wasOpen.pair);
  // The Settings option "Only relevant pull requests"; on until the database answers, as when never saved.
  const [relevantPrsOnly, setRelevantPrsOnly] = useState(true);
  const [personas, setPersonas] = useState<Persona[] | null>(null);
  const [view, setView] = useState<View | null>(saved.view);
  // The assistant's tmux session once opened, kept mounted while hidden; shown until a project is selected.
  const [assistant, setAssistant] = useState<string | null>(null);
  const [assistantShown, setAssistantShown] = useState(false);
  const [assistantError, setAssistantError] = useState<string | null>(null);
  // Its terminal instead of its conversation, to answer a question there.
  const [assistantTerminal, setAssistantTerminal] = useState(false);
  useEffect(() => {
    if (selectedId) setAssistantShown(false);
  }, [selectedId]);
  // For the wait in followTeleport, which outlives the render that started it.
  const viewNow = useRef(view);
  viewNow.current = view;
  const newFocus = useRefocus();
  const { navOpen, contextId, sidebarRef, navButtonRef, navNow, queueOpen, queueAdded, setQueueAdded, sidebarWidth, setSidebarWidth, queueWidth, setQueueWidth, openNav, closeNav, openQueue, closeQueue } = usePhoneDrawers({ saved, wasOpen, selectedId, view, setSelectedId, setView });

  const { queueError, setQueueError, queueListError, briefId, setBriefId, showBrief, setShowBrief, allQueue, setAllQueue, workers, queueAhead, queuePaused, queueLimit, newItemOpen, setNewItemOpen, openNewItem, openNewItemRef, openTalk, deleteItem, setDeleteItem, archiveItem, setArchiveItem, archiveTarget, setArchiveTarget, briefNext, beforeMetrics, metricsShown, queueHere, briefItem, openWorker, workerAsked, projectWorkers, workerRows, queueCall } = useQueueState({ wasOpen, dialog, settingsOpen, pairOpen, archivedOpen, queueOpen, view, selectedId, contextId });

  // Capture phase on the window, so the shortcut works inside a terminal and never reaches xterm.
  useEffect(() => {
    const onKey = (e: globalThis.KeyboardEvent) => {
      if (e.key === "," && (isMac ? e.metaKey : e.ctrlKey) && !e.altKey && !e.shiftKey) {
        e.preventDefault();
        e.stopPropagation();
        if (!setupLockedRef.current) setSettingsOpen(true);
      }
      if (e.key.toLowerCase() === "n" && (isMac ? e.metaKey : e.ctrlKey) && !e.altKey && !e.shiftKey) {
        e.preventDefault();
        e.stopPropagation();
        openNewItemRef.current();
      }
      if (e.key.toLowerCase() === "f" && (isMac ? e.metaKey : e.ctrlKey) && !e.altKey && !e.shiftKey) {
        e.preventDefault();
        e.stopPropagation();
        setFindFocus((n) => n + 1);
      }
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, []);

  // The project whose saved view is being read; its view is not saved meanwhile, so an empty one does not overwrite it.
  const viewLoading = useRef<string | null>(saved.project);
  const selectedNow = useRef(selectedId);
  selectedNow.current = selectedId;
  useEffect(() => {
    try {
      localStorage.setItem(SELECTION_KEY, JSON.stringify({ project: selectedId, view }));
    } catch {}
    if (selectedId && viewLoading.current !== selectedId) invoke("save_project_state", { id: selectedId, state: { view } }).catch(() => {});
  }, [selectedId, view]);
  // Shows the view last open in project `id`, on any device. `over`: it replaces the current view, as at start-up;
  // otherwise it fills only an empty one, so a view the user opened while it loaded stays.
  const restoreView = (id: string, over = false) => {
    viewLoading.current = id;
    invoke<Record<string, unknown>>("get_project_state", { id })
      .then((s) => readView(s.view), () => null)
      .then((v) => {
        // Not when a tapped notification opened something since (viewLoading cleared).
        if (viewLoading.current !== id) return;
        viewLoading.current = null;
        if (selectedNow.current !== id) return;
        if (v) setView((cur) => (over ? v : cur ?? v));
      });
  };
  useEffect(() => {
    if (selectedId) restoreView(selectedId, true);
  }, []);

  useEffect(() => {
    invoke<Settings>("get_settings").then((s) => {
      setRelevantPrsOnly(s.relevant_prs_only);
      setPersonas(workPersonas(s.personas.personas));
    }, () => {});
    // The per-project ids of the "Only Relevant PRs" menu switch this setting replaced.
    try {
      localStorage.removeItem("worktreePrsOnly");
    } catch {}
  }, []);

  const { loadSessions, loadTmux, loads, load } = useSessions({ setSessionsFetches, setSessions, setSessionsDone, setTmuxSessions, setProjects, setDialog, setLoadError });

  // Copies the switch an older version kept in this window's storage into the database, once; on the phone that list
  // is the phone's own, so it is left alone. Each id leaves the list once saved, and the key goes when none is left.
  useEffect(() => {
    if (isRemote) return;
    const ids = readIds(PRODUCTION_QUALITY_KEY);
    if (!ids.length) return;
    let left = ids;
    Promise.allSettled(
      ids.map((id) =>
        invoke("set_project_production", { id, production: true }).then(() => {
          left = left.filter((x) => x !== id);
          try {
            if (left.length) localStorage.setItem(PRODUCTION_QUALITY_KEY, JSON.stringify(left));
            else localStorage.removeItem(PRODUCTION_QUALITY_KEY);
          } catch {}
        }),
      ),
    ).then(() => load());
  }, [load]);

  // Poll so the orb goes out when a linked session ends.
  useEffect(() => {
    let busy = false;
    // Skipped while the last one still waits: for the page to be shown again, or for a slow answer.
    const refresh = () => {
      if (busy) return;
      busy = true;
      shown()
        .then(() =>
          Promise.all([
            loadSessions(),
            loadTmux(),
            load(true),
          ]),
        )
        .finally(() => (busy = false));
    };
    refresh();
    const timer = setInterval(refresh, 5000);
    return () => clearInterval(timer);
  }, [loadSessions, loadTmux, load]);

  async function mutate(
    cmd: string,
    args: Record<string, unknown>,
    then?: (p: Project) => void,
  ): Promise<string | null> {
    try {
      const p = await invoke<Project>(cmd, args);
      then?.(p);
      await load();
      return null;
    } catch (e) {
      return String(e);
    }
  }

  function stopCreating() {
    newFocus.arm();
    setCreating(false);
  }

  async function startCloud(p: Project, path: string, text: string): Promise<string | null> {
    try {
      const started = await invoke<{ name: string; teleport: boolean }>("start_cloud", { id: p.id, path, text });
      await Promise.all([load(), loadTmux()]);
      setSelectedId(p.id);
      setView({ session: `cloud:${started.name}` });
      setCloudNote(null);
      if (started.teleport) followTeleport(p, started.name, text, false);
      return null;
    } catch (e) {
      return String(e);
    }
  }

  // `claude --teleport` only runs in a checkout of the cloud session's repository and names it otherwise, so this
  // watches the terminal for that, then starts it again in the project's checkout, cloning the repository first if
  // there is none. It stops once the user shows something else or the session ends; a second refusal is shown, not retried.
  async function followTeleport(p: Project, name: string, text: string, again: boolean) {
    const key = `cloud:${name}`;
    // shortcut: 60 s, enough to answer Claude Code's trust prompt; watch longer if users take longer than that.
    for (let i = 0; i < 60; i++) {
      await new Promise((r) => setTimeout(r, 1000));
      if (viewNow.current?.session !== key) return;
      let found: [string, string] | null;
      try {
        found = await invoke<[string, string] | null>("teleport_repo", { name });
      } catch {
        return;
      }
      if (!found) continue;
      const [repo, line] = found;
      if (again) return setCloudNote({ id: p.id, message: line, error: true });
      try {
        let dir = await invoke<string | null>("repo_folder", { id: p.id, repo });
        if (!dir) {
          setCloudNote({ id: p.id, message: `Cloning ${repo} to open the cloud session in it…` });
          dir = await invoke<string>("clone_repo", { id: p.id, repo });
          const err = await addPath(p, dir);
          if (err) throw err;
        }
        if (viewNow.current?.session !== key) return setCloudNote(null);
        // Started before the first one ends, so its tmux name, and so its row, is never the first one's.
        const started = await invoke<{ name: string }>("start_cloud", { id: p.id, path: dir, text });
        await invoke("end_cloud", { id: p.id, name });
        await Promise.all([load(), loadTmux()]);
        setView({ session: `cloud:${started.name}` });
        setCloudNote(null);
        return followTeleport(p, started.name, text, true);
      } catch (e) {
        return setCloudNote({ id: p.id, message: `Could not open the cloud session in ${repo}: ${e}`, error: true });
      }
    }
  }

  async function addProjectContext(p: Project): Promise<string | null> {
    // The folder picker would open on the Mac's screen, so the phone lists the folders location instead.
    if (isRemote) return setDialog({ kind: "folder", id: p.id }), null;
    try {
      const path = await invoke<string | null>("pick_folder");
      return path ? await addPath(p, path) : null;
    } catch (e) {
      return String(e);
    }
  }

  async function addRepo(p: Project, repo: string): Promise<string | null> {
    try {
      return await addPath(p, await invoke<string>("clone_repo", { id: p.id, repo }));
    } catch (e) {
      return String(e);
    }
  }

  // Adds the folder to the project; a folder already there is left alone. Workers started from then on get it.
  async function addPath(p: Project, path: string): Promise<string | null> {
    await invoke<boolean>("add_project_context", { id: p.id, path });
    await load();
    return null;
  }

  // Takes the folder off the project only; nothing on disk changes, and running workers keep it.
  async function removePath(p: Project, path: string): Promise<string | null> {
    try {
      const removed = await invoke<boolean>("remove_project_context", { id: p.id, path });
      await load();
      if (!removed) return null;
      // A pull request or file of the folder open from the project's panel would stay on screen.
      setView((v) => (v?.session === "project" && v.cwd === path ? null : v));
      return null;
    } catch (e) {
      return String(e);
    }
  }

  function closeDialog() {
    setDialog(null);
    // The menu item that opened the dialog is gone, so focus goes back to the menu's button.
    document.getElementById(`actions-${dialog?.id}`)?.focus();
  }

  async function unarchive(id: string) {
    const message = await mutate("unarchive_project", { id });
    setUnarchiveError(message ? { id, message } : null);
  }

  // Clears the selection as Archive does, and drops the id from the menu switches' lists.
  async function deleteProject(id: string): Promise<string | null> {
    try {
      await invoke("delete_project", { id });
    } catch (e) {
      return String(e);
    }
    setDialog(null);
    setSelectedId((s) => (s === id ? null : s));
    await load();
    return null;
  }

  const active = projects.filter((p) => !p.archived);
  const archived = projects.filter((p) => p.archived);

  const { drag, setDrag, dragStart, dragged, projectList, dragClass, dropIndex, endDrag, dropProject } = useProjectDrag({ projects, active, loads, setProjects, setLoadError, load });
  const selected = active.find((p) => p.id === selectedId);
  // The project the queue and the project buttons act on.
  const context = selected;
  openNewItemRef.current = () => {
    if (!context || newItemOpen || setupLockedRef.current) return;
    openNewItem();
  };
  // The setup-finished message stays until a project is picked or created.
  useEffect(() => setSetup((s) => (s?.done ? null : s)), [selectedId]);
  const dialogProject = active.find((p) => p.id === dialog?.id);
  // The project's own row first, then the sessions an older version started per folder while they run, then running
  // cloud sessions, then hand-linked running sessions. A row's tmux session matches the Claude session in it. A
  // session matched to a row is not listed again.
  function projectRows(p: Project): Row[] {
    const claimed = new Set<Session>();
    const claim = (match: (s: Session) => boolean) => {
      const session = sessions.find((s) => !claimed.has(s) && match(s));
      if (session) claimed.add(session);
      return session;
    };
    const live = (t: string | null) => (t && tmuxSessions.includes(t) ? t : null);
    const old = p.project_contexts.flatMap((f): Row[] => {
      const alive = live(f.tmux_session);
      return alive ? [{ key: `old:${alive}`, old: f, session: claim((s) => s.tmuxSession === alive), tmux: alive, cwds: [f.path] }] : [];
    });
    const cloud = p.cloud_sessions
      .filter((c) => live(c.tmux_session))
      .map((c): Row => {
        const session = claim((s) => s.tmuxSession === c.tmux_session);
        return { key: `cloud:${c.tmux_session}`, cloud: c, session, tmux: c.tmux_session, cwds: session ? [session.cwd] : [] };
      });
    const own: Row = { key: "project", project: true, tmux: null, cwds: p.project_contexts.map((f) => f.path) };
    const linked = sessions
      .flatMap((s): Row[] =>
        !claimed.has(s) && s.bridgeSessionId && p.session_ids.includes(s.bridgeSessionId)
          ? [{ key: s.bridgeSessionId, session: s, tmux: s.tmuxSession, cwds: [s.cwd] }]
          : [],
      );
    return [own, ...old, ...cloud, ...linked];
  }
  const { waitingTargets, waiting, unread, seenError } = useWaiting({ projectRows, selectedId, swept, allQueue, workers, active, briefId, view });
  const { projectsLoaded } = usePrSweep({ projects, active, projectRows, setSwept });
  const { terminals, viewRow, viewSession, openTerminalLink } = useNotificationTargets({ projectsLoaded, active, selected, selectedId, view, allQueue, projectRows, viewLoading, briefNext, navNow, restoreView, setSelectedId, setView, setBriefId, setShowBrief, setAssistantShown, setArchiveTarget, openQueue, closeQueue });
  // Ignores a second click until the first is saved, so both cannot send the same value.
  const qualitySaving = useRef(new Set<string>());
  async function toggleQuality(p: Project) {
    if (qualitySaving.current.has(p.id)) return;
    qualitySaving.current.add(p.id);
    const production = !p.production;
    const err = await mutate("set_project_production", { id: p.id, production });
    qualitySaving.current.delete(p.id);
    // shortcut: workers already running keep the rules they started with; tell them if a mid-task switch matters.
    if (err) return setLoadError(err);
  }
  // Starts a conversation agent in its own tmux session, outside the queue, and opens its page.
  async function startConversation(p: Project, text: string, images: string[], model?: string) {
    try {
      const item = await invoke<QueueItem>("start_conversation", { project: p.id, text, images, model });
      setQueueError(null);
      setAllQueue((w) => [...w, item]);
      setBriefId(item.id);
      setShowBrief(false);
      return true;
    } catch (e) {
      setQueueError(String(e));
      return false;
    }
  }
  // Opens the conversation that settles clarify item `id`, starting it on Opus the first time with `answers`, the user's
  // answer to each of the triager's questions; false when it could not.
  async function openClarify(id: number, answers?: string[]) {
    try {
      const item = await invoke<QueueItem>("open_clarify", { id, answers: answers ?? null });
      setQueueError(null);
      setAllQueue((w) => (w.some((i) => i.id === item.id) ? w : [...w, item]));
      setBriefId(item.id);
      setShowBrief(false);
      return true;
    } catch (e) {
      setQueueError(String(e));
      return false;
    }
  }
  // The tmux session shown below an agent's tab bar (its Terminal tab); null shows the transcript.
  const [paneTerminal, setPaneTerminal] = useState<string | null>(null);
  useEffect(() => setPaneTerminal(null), [view, briefId, showBrief, selectedId]);
  const showPane = async (pane: string) => setPaneTerminal(await invoke<string>("show_pane", { pane }));
  // An agent's page: its transcript, or only its tab bar above its terminal (shown in .panes below).
  const agentPage = (log: ReactNode) => <div className={paneTerminal ? "pane bar-only" : "pane"}>{log}</div>;
  // The project menu's Add items, shared with the buttons shown for an empty project.
  function adds(p: Project) {
    return {
      onAddProjectContext: () => addProjectContext(p),
      onAddRepo: () => setDialog({ kind: "repo", id: p.id }),
      onConnect: () => {
        loadSessions();
        setDialog({ kind: "connect", id: p.id });
      },
      onAddCloud: () => setDialog({ kind: "cloud", id: p.id }),
    };
  }

  async function openAssistant() {
    setSelectedId(null);
    setView(null);
    setAssistantShown(true);
    setAssistantTerminal(false);
    setAssistantError(null);
    closeNav();
    try {
      setAssistant(await invoke<string>("start_assistant"));
    } catch (e) {
      setAssistantError(String(e));
    }
  }

  function paneContent() {
    // A working item shows its worker's page instead of its brief; an open brief switches when the worker starts.
    if (openWorker?.worker_session_id)
      return agentPage(
        <>
          {openWorker.waiting && (
            <p className="waiting-tree">
              <SadPanda reason={openWorker.waiting} /> Waiting for a working tree: {openWorker.waiting}
            </p>
          )}
          <LogView
            key={`worker-${openWorker.id}`}
            sessionId={openWorker.worker_session_id}
            transcript={openWorker.worker_session_id}
            agent={{ name: itemTitle(openWorker), working: openWorker.agent_working, pane: openWorker.worker_pane, persona: openWorker.persona, model: openWorker.model, tokens: openWorker.agent_tokens, asked: openWorker.agent_asked ?? workerAsked }}
            conversation={openWorker.state === "talking"}
            onTerminal={showPane}
            handoff={{ id: openWorker.id, kind: openWorker.agent_kind, folder: openWorker.agent_folder }}
            terminal={!!paneTerminal}
            onTranscript={() => setPaneTerminal(null)}
            itemId={openWorker.id}
            project={openWorker.project_id}
          />
        </>
      );
    if (briefId !== null)
      return briefItem ? (
        <BriefView
          key={briefItem.id}
          item={briefItem}
          error={queueError}
          personas={personas}
          projects={projects}
          call={queueCall}
          onDelete={() => (setQueueError(null), setDeleteItem(briefItem))}
          onArchive={() => (setQueueError(null), setArchiveItem(briefItem))}
          onMoved={() => setBriefId(null)}
          onPr={(pr, cwd) => (context && setSelectedId(context.id), setView({ session: "project", pr, cwd }))}
          onClarify={(answers) => openClarify(briefItem.id, answers)}
        />
      ) : (
        <p className="muted">This item is no longer in the queue.</p>
      );
    if (metricsShown && selected)
      return (
        <MetricsPane
          key={selected.id}
          project={selected}
          onClose={() => {
            const b = beforeMetrics.current;
            beforeMetrics.current = null;
            if (b) setSelectedId(b.project);
            setView(b ? b.view : { session: view!.session });
          }}
        />
      );
    // Nothing in it: no folder and no session running.
    if (selected && !selected.project_contexts.length && projectRows(selected).every((r) => r.project)) {
      const a = adds(selected);
      const id = selected.id;
      return (
        <div className="start">
          <p className="muted">This project is empty. Add something to start:</p>
          <div>
            <button
              onClick={async () => {
                const message = await a.onAddProjectContext();
                setAddError(message ? { id, message } : null);
              }}
            >
              Add project context…
            </button>
            <button onClick={a.onAddRepo}>Add repository…</button>
            <button onClick={a.onConnect}>Add Remote Control session…</button>
            <button onClick={a.onAddCloud}>Add Claude cloud session…</button>
          </div>
          {addError?.id === id && <p className="error">{addError.message}</p>}
        </div>
      );
    }
    if (!viewRow) return <p className="muted">Select a session or agent to show it here.</p>;
    // Only from the view that asked, so a late reply does not move a user who has gone elsewhere.
    const showTerminal = () =>
      setView((v) => (v && view && v.session === view.session && v.pr === view.pr && v.cwd === view.cwd && v.file === view.file ? { session: v.session } : v));
    if (view?.file !== undefined)
      return (
        <FileView
          key={`${viewRow.key}/${view.file}`}
          cwd={view.cwd ?? viewSession?.cwd ?? viewRow.cwds[0] ?? ""}
          path={view.file}
          name={view.label ?? view.file}
          project={selected!.id}
          tree={view.tree}
          onSent={showTerminal}
        />
      );
    if (view?.artifact !== undefined) return <ArtifactView url={view.artifact} />;
    if (view?.pr !== undefined)
      return view.cwd ? (
        <DiffView
          key={`${view.cwd}#${view.pr}`}
          project={selected!.id}
          name={selected!.name}
          cwd={view.cwd}
          number={view.pr}
          workers={projectWorkers}
          production={selected!.production}
          multi={viewRow.cwds.length > 1}
          chat={{ error: queueError, onOpen: () => setQueueError(null), onStart: (text, images, model) => startConversation(selected!, text, images, model) }}
          onMerged={showTerminal}
          onOpenPr={(pr) => setView({ session: view.session, pr, cwd: view.cwd })}
          onSent={showTerminal}
          onWorker={(id) => {
            setBriefId(id);
            setShowBrief(false);
          }}
        />
      ) : (
        <p className="muted">This session is not running.</p>
      );
    if (viewRow.tmux) return null;
    return viewSession ? (
      <p className="muted">This session is not running inside tmux, so it cannot be shown here.</p>
    ) : (
      <p className="muted">This session is not running.</p>
    );
  }

  return (
    <div
      className={["app", navOpen && "nav-open", queueOpen && "queue-open", queueWidth < QUEUE_BREAKS.hide && "queue-closed", sidebarWidth < SIDEBAR_BREAKS.hide && "sidebar-closed"].filter(Boolean).join(" ")}
      style={{ "--sidebar-w": `${sidebarWidth < SIDEBAR_BREAKS.hide ? 0 : Math.max(sidebarWidth, SIDEBAR_BREAKS.min)}px`, "--queue-w": `${queueWidth}px` } as CSSProperties}
    >
      <aside
        id="nav"
        className={setupLocked ? "sidebar setup-locked" : "sidebar"}
        ref={sidebarRef}
        tabIndex={-1}
        aria-label="Projects and sessions"
        onKeyDown={(e) => {
          // Fields, lists and menus in the drawer take Escape first (they preventDefault); a dialog closes itself.
          if (e.key === "Escape" && !e.defaultPrevented && !(e.target as Element).closest("dialog")) closeNav();
        }}
      >
        {/* While setup runs, all but the update check is inert: no clicks, no keyboard focus. */}
        <div className="sidebar-top" inert={setupLocked}>
          {creating ? (
            <NameField
              id="new-project"
              label="New project name"
              onSubmit={(name) =>
                mutate("create_project", { name }, (p) => {
                  setSelectedId(p.id);
                  stopCreating();
                })
              }
              onCancel={stopCreating}
            />
          ) : (
            <>
              <button ref={newFocus.ref} className="new" onClick={() => setCreating(true)}>
                New project
              </button>
              <button title="Perform workspace actions, report bugs, ask for features." onClick={openAssistant}>
                Meta
              </button>
            </>
          )}
        </div>
        {loadError && <p className="error">{loadError}</p>}
        {collapsedFailed && <p className="error">{collapsedFailed}</p>}
        {seenError && <p className="error">{seenError}</p>}
        <ul
          ref={projectList}
          className="list"
          aria-label="Projects"
          inert={setupLocked}
          // Pointer events, not HTML drag and drop: Tauri's window takes drag events for dropped files.
          onPointerDown={(e) => {
            const li = (e.target as Element).closest(".row-main .name")?.closest("li.row[data-id]");
            if (e.button !== 0 || !li) return;
            const start: NonNullable<typeof dragStart.current> = { id: li.getAttribute("data-id")!, y: e.clientY };
            const list = e.currentTarget;
            const pointer = e.pointerId;
            if (e.pointerType !== "mouse")
              start.timer = setTimeout(() => {
                start.live = true;
                list.setPointerCapture(pointer);
                setDrag({ id: start.id, to: dropIndex(list, start.y) });
              }, 300);
            dragStart.current = start;
          }}
          onPointerMove={(e) => {
            const start = dragStart.current;
            if (start && !(e.buttons & 1)) return endDrag(); // released outside the list before the drag began
            if (!start || (!drag && Math.abs(e.clientY - start.y) < 5)) return;
            if (!drag && start.timer) return endDrag(); // a finger moved before the long press: it scrolls
            if (!drag) e.currentTarget.setPointerCapture(e.pointerId);
            setDrag({ id: start.id, to: dropIndex(e.currentTarget, e.clientY) });
          }}
          onPointerUp={() => {
            dragged.current = !!drag;
            setTimeout(() => (dragged.current = false));
            dropProject();
          }}
          onPointerCancel={endDrag}
          // The click that ends a drag does not open the project.
          onClickCapture={(e) => {
            if (dragged.current) e.stopPropagation();
          }}
          // Android's long press opens the project's menu; not while it drags the project.
          onContextMenuCapture={(e) => {
            if (dragStart.current?.live) (e.preventDefault(), e.stopPropagation());
          }}
        >
          {active.map((p, i) => (
            <ProjectRow
              key={p.id}
              dragClass={dragClass(i)}
              project={p}
              selected={p.id === context?.id}
              rows={projectRows(p)}
              waiting={waiting(p)}
              unread={unread(p)}
              onSelect={() => {
                // Selecting another project replaces the old one's page, brief and terminal with its own last view.
                if (p.id === selectedId) return;
                const target = pickSoleTarget(waitingTargets(p), [...unread(p)]);
                setSelectedId(p.id);
                if (target === null) {
                  setView(null);
                  restoreView(p.id);
                  return;
                }
                // Not the project's last view: a restore still loading would replace the target.
                viewLoading.current = null;
                if (typeof target === "number") {
                  // The selection change closes the brief unless it is the next one.
                  briefNext.current = target;
                  setBriefId(target);
                  setShowBrief(false);
                  setView(null);
                } else {
                  setView(target);
                  if (target.pr === undefined) focusMessageBox();
                }
                closeNav();
              }}
              view={p.id === selectedId ? view : null}
              onPrs={onPrs}
              note={cloudNote?.id === p.id ? cloudNote : null}
              workers={p.id === context?.id ? workerRows : undefined}
              openWorker={briefId}
              onWorker={(id) => {
                setBriefId(id);
                setShowBrief(false);
                closeNav();
              }}
              onView={(v) => {
                setSelectedId(p.id);
                setView(v);
                closeNav();
              }}
              onRename={(name) => mutate("rename_project", { id: p.id, name })}
              onArchive={async () => {
                setDialog({ kind: "archive", id: p.id });
                return null;
              }}
              onDelete={() => setDialog({ kind: "delete", id: p.id })}
              {...adds(p)}
              onRemoveProjectContext={(path) => removePath(p, path)}
              onAddFile={() => setDialog({ kind: "file", id: p.id })}
              onRemoveFile={async (path) => {
                try {
                  await invoke("remove_important_file", { id: p.id, path });
                  await load();
                  return null;
                } catch (e) {
                  return String(e);
                }
              }}
              onSettings={() => setDialog({ kind: "settings", id: p.id })}
              onMetrics={() => {
                if (!view?.metrics) beforeMetrics.current = { project: selectedId, view };
                setSelectedId(p.id);
                setView({ session: view?.session ?? "project", metrics: true });
                closeNav();
              }}
              worktreePrsOnly={relevantPrsOnly}
              sessionsFetches={sessionsFetches}
              sessionsBusy={sessionsBusy}
              onToggleAutomatic={() =>
                invoke("set_project_automatic", { id: p.id, on: !p.automatic }).then(
                  () => Promise.all([load(), loadTmux()]),
                  (e) => setLoadError(String(e)),
                )
              }
              productionQuality={p.production}
              accountTag={accountTag(p)}
            />
          ))}
        </ul>
        <section className="archived" inert={setupLocked}>
          <div className="archived-head">
            <button
              className="disclosure"
              aria-expanded={archivedOpen}
              aria-controls="archived-list"
              onClick={() => setArchivedOpen(!archivedOpen)}
            >
              Archived
            </button>
            {!isRemote && (
              <button className="pair-open" onClick={() => setPairOpen(true)}>
                <QrIcon /> Pair phone
              </button>
            )}
          </div>
          <ul id="archived-list" className="list" hidden={!archivedOpen}>
            {archived.map((p) => (
              <li key={p.id} className="row">
                <div className="row-main">
                  <span className="name">{p.name}</span>
                  <button
                    className="unarchive"
                    aria-label={`Unarchive ${p.name}`}
                    aria-describedby={unarchiveError?.id === p.id ? `unarchive-${p.id}-error` : undefined}
                    onClick={() => unarchive(p.id)}
                  >
                    Unarchive
                  </button>
                </div>
                {unarchiveError?.id === p.id && (
                  <p id={`unarchive-${p.id}-error`} className="error">
                    {unarchiveError.message}
                  </p>
                )}
              </li>
            ))}
            {archived.length === 0 && <li className="muted">No archived projects</li>}
          </ul>
        </section>
        {pairOpen && <PairPhoneDialog onClose={() => setPairOpen(false)} />}
        <button className="settings-open" inert={setupLocked} onClick={() => setSettingsOpen(true)}>
          Settings <kbd>{SETTINGS_SHORTCUT}</kbd>
        </button>
        {settingsOpen && (
          <SettingsDialog onClose={() => setSettingsOpen(false)} onSaved={(s) => {
              setRelevantPrsOnly(s.relevant_prs_only);
              setPersonas(workPersonas(s.personas.personas));
            }} />
        )}
        <AccountUsageRows />
        {!isRemote && <HandsOnTime />}
        {!isRemote && <BreakAlert />}
        {!isRemote && <NewPluginAlert />}
        <Updates />
      </aside>
      {sidebarWidth > 0 && (
        <ResizeHandle
          label="Sidebar width"
          side="left"
          value={Math.max(sidebarWidth, SIDEBAR_BREAKS.min)}
          min={1}
          max={520}
          floor={SIDEBAR_BREAKS.min}
          set={setSidebarWidth}
          done={() => setSidebarWidth((w) => (w < SIDEBAR_BREAKS.hide ? 0 : Math.max(w, SIDEBAR_BREAKS.min)))}
        />
      )}
      {navOpen && <div className="nav-backdrop" onClick={closeNav} />}
      <main className="main">
        <div className="main-bar">
          <button
            ref={navButtonRef}
            className="nav-open-button"
            aria-label="Projects and sessions"
            aria-controls="nav"
            aria-expanded={navOpen}
            onClick={openNav}
          >
            ☰
          </button>
          <button className="sidebar-open-button" aria-label="Show sidebar" title="Show sidebar" onClick={() => setSidebarWidth(SIDEBAR_BREAKS.min)}>
            <SidebarIcon />
          </button>
          <h1 className="main-title">
            {view && viewRow && (
              <span className="muted">
                {view.label ??
                  (view.pr !== undefined ? `Pull request #${view.pr}` : viewSession?.name ?? "Session")}
              </span>
            )}
          </h1>
          {context && !setupLocked && (
            <>
              <button className="bar-new" aria-label="New item" title="New item" onClick={openNewItem}>
                <PlusIcon />
              </button>
              <button className="bar-talk" aria-label="New chat" title="New chat" onClick={openTalk}>
                <TalkIcon />
              </button>
              <AskMenu production={context.production} onToggleProduction={() => toggleQuality(context)} />
            </>
          )}
          {context && !setupLocked && !metricsShown && (
            <button className="queue-open-button" aria-label={`Queue of ${context.name}`} aria-controls="queue" aria-expanded={queueOpen} onClick={() => (queueLayout.matches ? openQueue() : setQueueWidth(500))}>
              <QueueIcon />
              {context.queue > 0 && <span className="queue-count">{context.queue}</span>}
            </button>
          )}
        </div>
        {dialog?.kind === "connect" && dialogProject && (
          <ConnectDialog
            sessions={sessions.filter((s): s is Session & { bridgeSessionId: string } => !!s.bridgeSessionId)}
            linked={dialogProject.session_ids}
            onToggle={(sessionId, connected) =>
              mutate("set_project_session", { id: dialogProject.id, sessionId, connected })
            }
            onClose={closeDialog}
          />
        )}
        <ColdDialog />
        <SecretDialog />
        {isRemote && <PhoneWelcome />}
        {dialog?.kind === "repo" && dialogProject && (
          <RepoDialog onAdd={(repo) => addRepo(dialogProject, repo)} onClose={closeDialog} />
        )}
        {dialog?.kind === "folder" && dialogProject && (
          <FolderDialog
            projectContexts={dialogProject.project_contexts}
            onAdd={async (path) => {
              try {
                return await addPath(dialogProject, path);
              } catch (e) {
                return String(e);
              }
            }}
            onClose={closeDialog}
          />
        )}
        {dialog?.kind === "file" && dialogProject && (
          <FileDialog
            project={dialogProject}
            onAdd={async (path) => {
              try {
                await invoke("add_important_file", { id: dialogProject.id, path });
                await load();
                return null;
              } catch (e) {
                return String(e);
              }
            }}
            onClose={closeDialog}
          />
        )}
        {dialog?.kind === "cloud" && dialogProject && (
          <CloudDialog
            project={dialogProject.id}
            projectContexts={dialogProject.project_contexts}
            onStart={(path, text) => startCloud(dialogProject, path, text)}
            onClose={closeDialog}
          />
        )}
        {dialog?.kind === "delete" && dialogProject && (
          <DeleteDialog project={dialogProject} onDelete={() => deleteProject(dialogProject.id)} onClose={closeDialog} />
        )}
        {dialog?.kind === "archive" && dialogProject && (
          <ArchiveDialog
            project={dialogProject}
            onArchive={() =>
              mutate("archive_project", { id: dialogProject.id }, () => {
                setDialog(null);
                setSelectedId((s) => (s === dialogProject.id ? null : s));
              })
            }
            onClose={closeDialog}
          />
        )}
        {dialog?.kind === "settings" && dialogProject && (
          <ProjectSettingsDialog
            project={dialogProject}
            onAccount={async (account) => {
              await invoke("set_project_account", { id: dialogProject.id, account });
              await Promise.all([load(), loadTmux()]);
            }}
            onDependabotPrs={async (on, overrides) => {
              await invoke("set_project_dependabot_prs", { id: dialogProject.id, on, overrides });
              await load();
            }}
            onClose={closeDialog}
          />
        )}
        {context && !setupLocked && (
          <AskControls
            name={context.name}
            onTalk={openTalk}
            production={context.production}
            onToggleProduction={() => toggleQuality(context)}
          />
        )}
        {setup && !setup.done ? (
          <Setup check={setup.check} />
        ) : selected && !setup ? (
          paneContent()
        ) : assistantShown && !setup ? (
          <AssistantView session={assistant} error={assistantError} onRetry={openAssistant} terminal={assistantTerminal} onTerminal={setAssistantTerminal} />
        ) : (
          <div className="empty">
            <p>{setup ? "Setup is finished: Harness has everything it needs." : "No project selected."}</p>
            {setup?.check.restart && <p>Quit Harness (⌘Q) and open it again, so it can run what was just installed.</p>}
            <p className="muted">
              Pick a project from the sidebar, or use <strong>New project</strong> to create one.
            </p>
          </div>
        )}
        {/* Inert under an open drawer, so a terminal cannot take focus (and open the keyboard) behind it. */}
        <div className="panes" inert={(queueOpen && queueLayout.matches) || (navOpen && phoneLayout.matches)}>
          {assistant && (
            <SessionTerminal key={`assistant:${assistant}`} tmuxSession={assistant} shown={assistantShown && assistantTerminal && !setup} onLink={openTerminalLink} />
          )}
          {terminals.map((t) => (
            <SessionTerminal key={t} tmuxSession={t} shown={!setup && (paneTerminal ? paneTerminal === t : briefId === null && viewRow?.tmux === t && view?.pr === undefined && view?.file === undefined && view?.artifact === undefined && !view?.metrics)} onLink={openTerminalLink} />
          ))}
          {/* A queue worker or conversation runs in a tmux session of its own, which no row attaches. */}
          {paneTerminal && !terminals.includes(paneTerminal) && (
            <SessionTerminal key={`pane:${paneTerminal}`} tmuxSession={paneTerminal} shown={!setup} onLink={openTerminalLink} />
          )}
        </div>
      </main>
      {context && !setup && !metricsShown && (
        <>
          {queueOpen && <div className="queue-backdrop" onClick={closeQueue} />}
          {/* min 1, not 0: the handle stays mounted while a drag hides the queue, so the drag can widen it again. */}
          {queueWidth > 0 && (
            <ResizeHandle label="Queue width" side="right" value={queueWidth} min={1} max={750} set={setQueueWidth} done={() => setQueueWidth((w) => (w < QUEUE_BREAKS.hide ? 0 : w))} />
          )}
          <QueueColumn
            project={context.id}
            name={context.name}
            items={queueHere}
            error={queueError ?? queueListError}
            personas={personas}
            phone={phoneLayout.matches}
            width={queueLayout.matches ? null : queueWidth}
            open={briefId}
            ahead={queueAhead}
            paused={queuePaused}
            limit={queueLimit}
            call={queueCall}
            added={queueAdded}
            onOpen={(id, brief = false) => {
              setBriefId(id);
              setShowBrief(brief);
              closeQueue();
            }}
            onDelete={(item) => (setQueueError(null), setDeleteItem(item))}
            onPr={(pr, cwd) => (setSelectedId(context.id), setView({ session: "project", pr, cwd }), closeQueue())}
            unread={unread(context)}
            target={archiveTarget}
            onTargetShown={() => setArchiveTarget(null)}
            onNewItem={openNewItem}
          />
        </>
      )}
      {context && newItemOpen && (
        <NewItemDialog
          key={newItemOpen}
          project={context.id}
          name={context.name}
          talk={newItemOpen === "talk"}
          error={queueError}
          onAdd={async (text, images, model) => {
            if (newItemOpen === "talk") return startConversation(context, text, images, model);
            const ok = await queueCall("add_queue_item", { project: context.id, text, images });
            if (ok) {
              if (queueLayout.matches) openQueue();
              setQueueAdded((n) => n + 1);
            }
            return ok;
          }}
          onClose={() => setNewItemOpen(null)}
        />
      )}
      {deleteItem && (
        <DeleteItemDialog
          item={deleteItem}
          error={queueError}
          onDelete={async () => {
            const ok = await queueCall("delete_queue_item", { id: deleteItem.id });
            if (ok && briefId === deleteItem.id) setBriefId(null);
            return ok;
          }}
          onClose={() => setDeleteItem(null)}
        />
      )}
      {archiveItem && (
        <ArchiveItemDialog
          item={archiveItem}
          error={queueError}
          onArchive={async (closePr) => {
            const ok = await queueCall("archive_item", { id: archiveItem.id, closePr });
            if (ok && briefId === archiveItem.id) setBriefId(null);
            return ok;
          }}
          onClose={() => setArchiveItem(null)}
        />
      )}
      {findFocus > 0 && <FindBar focus={findFocus} onClose={() => setFindFocus(0)} />}
    </div>
  );
}
