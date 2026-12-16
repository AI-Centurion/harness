import { useCallback, useEffect, useRef, useState, useSyncExternalStore, type CSSProperties, type KeyboardEvent, type ReactNode, type RefObject } from "react";
import { invoke, isRemote, shown } from "./transport";
import { collapsedError, type Persona, type Project, type PullRequest, QUEUE_BREAKS, type QueueItem, type Row, type Session, type SetupCheck, SIDEBAR_BREAKS, showsDependabot, subscribeCollapsed, usePhone, useRefocus, type View, workPersonas } from "./util";
import { type Settings } from "./settings";
import { ArchiveItemDialog, DeleteItemDialog, NewItemDialog } from "./queue";
import { AUTO, type ContextProgress, type ContextTab, type ContextToAdd, DevicePrompt } from "./dialogs";
import { isReadOnly, MeContext, useWhoami } from "./sharing";
import { ChatButton, ChatDrawer, SharedChat, type ShownPane, ShownPaneContext, useSharedChat } from "./chat";
import { ReadOnlyBanner } from "./readonly";
import { type Open, readOpen, useQueueState } from "./app/useQueueState";
import { useOptimisticCall } from "./app/useOptimisticCall";
import { queueLayout, usePhoneDrawers } from "./app/usePhoneDrawers";
import { useSessions } from "./app/useSessions";
import { useProjectDrag } from "./app/useProjectDrag";
import { useWaiting } from "./app/useWaiting";
import { setChimesOn } from "./app/useChimes";
import { type Swept, usePrSweep } from "./app/usePrSweep";
import { useNotificationTargets } from "./app/useNotificationTargets";
import { blockDefaultContextMenu } from "./contextMenu";
import { isMac, Sidebar } from "./app/Sidebar";
import { MainPane } from "./app/MainPane";
import { QueuePane } from "./app/QueuePane";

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

// Empties the Highlight before removing it, so the yellow goes even if WebKit misses the removal alone.
function clearMarks(highlight: RefObject<Highlight | null>) {
  highlight.current?.clear();
  highlight.current = null;
  CSS.highlights.delete("find");
}

function markRanges(highlight: RefObject<Highlight | null>, found: Range[]) {
  highlight.current = new Highlight(...found);
  CSS.highlights.set("find", highlight.current);
}

// Calls `run` 150 ms after the page's text last changed outside `bar`, as new transcript text settles; returns a
// function that stops watching.
function watchPageText(bar: RefObject<HTMLElement | null>, run: () => void): () => void {
  let timer = 0;
  const observer = new MutationObserver((records) => {
    // The bar's own count changing is not new text.
    if (records.every((r) => bar.current?.contains(r.target))) return;
    clearTimeout(timer);
    timer = window.setTimeout(run, 150);
  });
  observer.observe(document.body, { childList: true, subtree: true, characterData: true });
  return () => {
    observer.disconnect();
    clearTimeout(timer);
  };
}

// The on-screen matches of `query`, highlighted, and found again while the bar is open as the page's text changes.
function useHighlightedMatches(query: string, bar: RefObject<HTMLElement | null>): Range[] {
  const [ranges, setRanges] = useState<Range[]>([]);
  const highlight = useRef<Highlight | null>(null);
  useEffect(() => {
    if (!query) {
      clearMarks(highlight);
      setRanges([]);
      return;
    }
    let stopped = false;
    const run = () => {
      if (stopped) return;
      clearMarks(highlight);
      const found = findRanges(query, bar.current!);
      markRanges(highlight, found);
      setRanges(found);
    };
    run();
    const stopWatching = watchPageText(bar, run);
    return () => {
      stopped = true;
      stopWatching();
    };
  }, [query]);
  useEffect(() => () => clearMarks(highlight), []);
  return ranges;
}

// The bar's count: nothing without a query, the match stepped to once there is one, otherwise how many match.
function describeMatches(query: string, current: number, count: number): string {
  if (!query) return "";
  if (current >= 0) return `${current + 1} of ${count}`;
  return `${count} ${count === 1 ? "match" : "matches"}`;
}

// The match `by` steps from `current`, wrapping at either end.
const stepIndex = (current: number, by: number, count: number) => (current + by + count) % count;

// Cmd/Ctrl+F: highlights matching on-screen text in yellow with the CSS Custom Highlight API, which leaves the DOM alone.
// `focus` changes each time the shortcut is pressed, to focus the input again.
export function FindBar({ focus, onClose }: { focus: number; onClose: () => void }) {
  const barRef = useRef<HTMLDivElement>(null);
  const inputRef = useRef<HTMLInputElement>(null);
  const [query, setQuery] = useState("");
  const [current, setCurrent] = useState(-1);
  useEffect(() => {
    inputRef.current?.focus();
    inputRef.current?.select();
  }, [focus]);
  const ranges = useHighlightedMatches(query, barRef);
  const step = (by: number) => {
    if (!ranges.length) return;
    const i = stepIndex(current, by, ranges.length);
    setCurrent(i);
    ranges[i].startContainer.parentElement?.scrollIntoView({ block: "center" });
  };
  const onKeyDown = (e: KeyboardEvent<HTMLInputElement>) => {
    if (e.key === "Escape") onClose();
    else if (e.key === "Enter") step(e.shiftKey ? -1 : 1);
  };
  return (
    <div ref={barRef} className="find-bar" role="search">
      <input
        ref={inputRef}
        aria-label="Find on screen"
        placeholder="Find on screen"
        value={query}
        onChange={(e) => (setQuery(e.target.value), setCurrent(-1))}
        onKeyDown={onKeyDown}
      />
      <span className="muted" aria-live="polite">
        {describeMatches(query, current, ranges.length)}
      </span>
      <button aria-label="Close find" onClick={onClose}>✕</button>
    </div>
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

// The project, view and queue item (`brief`, its brief or worker) open when the app last ran.
function readSelection(): { project: string | null; view: View | null; brief: number | null } {
  try {
    const s = JSON.parse(localStorage.getItem(SELECTION_KEY) ?? "null");
    return { project: typeof s?.project === "string" ? s.project : null, view: readView(s?.view), brief: Number.isSafeInteger(s?.brief) ? s.brief : null };
  } catch {
    return { project: null, view: null, brief: null };
  }
}

// `projects` with `change` made to project `id`.
const patchProject = (id: string, change: Partial<Project>) => (projects: Project[]) => projects.map((p) => (p.id === id ? { ...p, ...change } : p));

// The change set_project_account makes: Automatic on, else Automatic off and the account (none for the main login).
const accountChange = (account: string): Partial<Project> => (account === AUTO ? { automatic: true } : { automatic: false, account: account || null });

export default function App() {
  // The projects as last loaded; `projects` shows them with the changes of the project commands still running.
  const [loadedProjects, setLoadedProjects] = useState<Project[]>([]);
  // Each folder's open pull requests and working trees, as the sweep below last found them.
  const [swept, setSwept] = useState<Swept>({});
  // The open project's 5 s poll replaces the sweep's older list, so the sidebar counts what the project shows.
  const onPrs = useCallback(
    (cwd: string, prs: PullRequest[]) =>
      setSwept((s) => (JSON.stringify(s[cwd]?.prs) === JSON.stringify(prs) ? s : { ...s, [cwd]: { prs, worktrees: s[cwd]?.worktrees ?? [], at: Date.now() } })),
    [],
  );
  const me = useWhoami();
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
  // A project command's error, kept apart from loadError because the list load that follows the command clears that.
  const [projectError, setProjectError] = useState<string | null>(null);
  const collapsedFailed = useSyncExternalStore(subscribeCollapsed, () => collapsedError);
  const [unarchiveError, setUnarchiveError] = useState<{ id: string; message: string } | null>(null);
  // What the app is doing for a cloud session the user added, or why it stopped, under the project's row.
  const [cloudNote, setCloudNote] = useState<{ id: string; message: string; error?: true } | null>(null);
  const [sessions, setSessions] = useState<Session[]>([]);
  const [sessionsFetches, setSessionsFetches] = useState(0);
  // Calls answered, so overlapping calls (the 5 s poll and refreshes after actions) count as in flight until all answer.
  const [sessionsDone, setSessionsDone] = useState(0);
  const sessionsBusy = sessionsDone < sessionsFetches;
  const [tmuxSessions, setTmuxSessions] = useState<string[]>([]);
  // The project whose Add project context, Remote Control, cloud session, project settings or delete dialog is open.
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

  const { queueError, setQueueError, queueListError, briefId, setBriefId, showBrief, setShowBrief, allQueue, setAllQueue, workers, queueAhead, queuePaused, queueLimit, newItemOpen, setNewItemOpen, openNewItem, openNewItemRef, openTalk, deleteItem, setDeleteItem, archiveItem, setArchiveItem, archiveTarget, setArchiveTarget, archivedItem, openArchived, briefNext, beforeMetrics, metricsShown, queueHere, briefItem, clarifyTalk, openWorker, workerAsked, projectWorkers, workerRows, agentCounts, queueCall: callQueue, queueBusy, endWorker, renameWorker } = useQueueState({ wasOpen, savedBrief: saved.brief, dialog, settingsOpen, pairOpen, archivedOpen, queueOpen, view, selectedId, contextId });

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
      if (e.key.toLowerCase() === "n" && (isMac ? e.metaKey : e.ctrlKey) && !e.altKey && e.shiftKey) {
        e.preventDefault();
        e.stopPropagation();
        openNewItemRef.current(true);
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
  useEffect(() => blockDefaultContextMenu(), []);

  // At start the view and queue item this window last showed open again, whatever another device saved for the project
  // since; the project's view on the back end fills in only when this window saved neither.
  const restoreAtStart = saved.view === null && saved.brief === null ? saved.project : null;
  // The project whose saved view is being read; its view is not saved meanwhile, so an empty one does not overwrite it.
  const viewLoading = useRef<string | null>(restoreAtStart);
  const selectedNow = useRef(selectedId);
  selectedNow.current = selectedId;
  useEffect(() => {
    try {
      localStorage.setItem(SELECTION_KEY, JSON.stringify({ project: selectedId, view, brief: briefId }));
    } catch {}
  }, [selectedId, view, briefId]);
  useEffect(() => {
    if (selectedId && viewLoading.current !== selectedId) invoke("save_project_state", { id: selectedId, state: { view } }).catch(() => {});
  }, [selectedId, view]);
  // Shows the view last open in project `id`, on any device, when none is open; a view the user opened while it loaded
  // stays.
  const restoreView = (id: string) => {
    viewLoading.current = id;
    invoke<Record<string, unknown>>("get_project_state", { id })
      .then((s) => readView(s.view), () => null)
      .then((v) => {
        // Not when a tapped notification opened something since (viewLoading cleared).
        if (viewLoading.current !== id) return;
        viewLoading.current = null;
        if (selectedNow.current !== id) return;
        if (v) setView((cur) => cur ?? v);
      });
  };
  useEffect(() => {
    if (restoreAtStart) restoreView(restoreAtStart);
  }, []);

  useEffect(() => {
    invoke<Settings>("get_settings").then((s) => {
      setRelevantPrsOnly(s.relevant_prs_only);
      setPersonas(workPersonas(s.personas.personas));
      setChimesOn(s.chimes);
    }, () => {});
    // The per-project ids of the "Only Relevant PRs" menu switch this setting replaced.
    try {
      localStorage.removeItem("worktreePrsOnly");
    } catch {}
  }, []);

  // Project commands that show their change at once. The busy key is the project id, so each project runs one at a time.
  const projectCalls = useOptimisticCall(loadedProjects, {
    onSuccess: () => setProjectError(null),
    onError: setProjectError,
    reload: () => void Promise.all([load(), loadTmux()]),
  });
  const projects = projectCalls.shown;
  const busyProjects = projectCalls.busy;
  const { loadSessions, loadTmux, loads, load } = useSessions({ setSessionsFetches, setSessions, setSessionsDone, setTmuxSessions, setProjects: setLoadedProjects, setDialog, setLoadError, loadStarted: projectCalls.loadStarted, loadLanded: projectCalls.loadLanded });
  // A queue command; pausing or resuming a queue also lists the projects again, for the pause icon in the sidebar.
  const queueCall: typeof callQueue = async (cmd, args) => {
    const ok = await callQueue(cmd, args);
    if (ok && cmd === "set_queue_paused") void load();
    return ok;
  };
  // Runs `cmd` on project `id`, showing `change` at once; an error puts the project back and goes to `onError`, else
  // to the sidebar's project error. False if it failed, or a command already runs on the project.
  const projectCall = (id: string, cmd: string, args: Record<string, unknown>, change: Partial<Project>, onError?: (message: string) => void) =>
    projectCalls.run({ cmd, args: { id, ...args }, key: id, expect: patchProject(id, change), onError });
  // A project command for a form that shows its own error: throws the command's error, or says another one is running.
  async function projectCallOrThrow(id: string, cmd: string, args: Record<string, unknown>, change: Partial<Project>) {
    let failed: string | null = null;
    const ran = await projectCall(id, cmd, args, change, (message) => (failed = message));
    if (!ran) throw failed ?? "Another change to this project is still saving.";
  }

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

  // Adds one context to the project without loading the projects again: a repository is cloned first. The error, or null.
  async function addContext(p: Project, item: ContextToAdd): Promise<string | null> {
    try {
      const path = item.kind === "repo" ? await invoke<string>("clone_repo", { id: p.id, repo: item.value }) : item.value;
      await invoke<boolean>("add_project_context", { id: p.id, path });
      return null;
    } catch (e) {
      return String(e);
    }
  }

  // Adds the Add project context dialog's list in order, reporting each item, then loads the projects once.
  async function addContexts(p: Project, items: ContextToAdd[], onProgress: ContextProgress) {
    for (const [i, item] of items.entries()) onProgress(i, await addContext(p, item));
    await load();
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
    if (await projectCall(id, "unarchive_project", {}, { archived: false }, (message) => setUnarchiveError({ id, message }))) setUnarchiveError(null);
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

  const { entries, drag, setDrag, dragStart, dragged, projectList, dragClass, dropIndex, endDrag, dropProject } = useProjectDrag({ projects, active, loads, setProjects: setLoadedProjects, setLoadError, load });
  const selected = active.find((p) => p.id === selectedId);
  // The project the queue and the project buttons act on.
  const context = selected;
  openNewItemRef.current = (talk) => {
    if (!context || newItemOpen || setupLockedRef.current) return;
    if (talk) openTalk();
    else openNewItem();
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
  const { waitingTargets, waiting, unread, seenError, prHere } = useWaiting({ projects, projectRows, selectedId, swept, allQueue, workers, active, briefId, view });
  const { projectsLoaded } = usePrSweep({ projects, active, allQueue, selectedId, projectRows, setSwept });
  const phone = usePhone();
  // The queue column, and on a desktop the chat under it.
  const queueShown = !!context && !setup && !metricsShown;
  const chatEmbedded = queueShown && !phone;
  const shared = useSharedChat(me, chatEmbedded, openQueue, closeQueue);
  const shownPane = useState<ShownPane | null>(null);
  // An invited guest has no sidebar and reads only the open chat's projects, every project the server gives for an All
  // chat: the pane shows one of them, the first when the one shown leaves the chat, and nothing when the chat has none.
  const guest = me.access === "guest";
  const chatProjects = active.map((p) => ({ id: p.id, name: p.name }));
  const scope = shared.current?.all ? active.map((p) => p.id) : (shared.current?.projects ?? []);
  const guestProject = guest && shared.current ? (scope.includes(selectedId ?? "") ? selectedId : (scope.find((id) => active.some((p) => p.id === id)) ?? null)) : selectedId;
  useEffect(() => {
    if (guestProject === selectedId) return;
    setSelectedId(guestProject);
    setView(null);
  }, [guestProject]);
  const openChatProject = (id: string) => {
    setSelectedId(id);
    setView(null);
    restoreView(id);
  };
  const { terminals, viewRow, viewSession, openTerminalLink } = useNotificationTargets({ projectsLoaded, active, selected, selectedId, view, allQueue, projectRows, viewLoading, briefNext, navNow, restoreView, setSelectedId, setView, setBriefId, setShowBrief, setAssistantShown, setArchiveTarget, openQueue, closeQueue });
  // shortcut: workers already running keep the rules they started with; tell them if a mid-task switch matters.
  const toggleQuality = (p: Project) => void projectCall(p.id, "set_project_production", { production: !p.production }, { production: !p.production });
  const toggleAutomatic = (p: Project) => void projectCall(p.id, "set_project_automatic", { on: !p.automatic }, { automatic: !p.automatic });
  const setAccount = (p: Project, account: string) => projectCallOrThrow(p.id, "set_project_account", { account }, accountChange(account));
  const setDependabotPrs = (p: Project, on: boolean, overrides: Record<string, boolean>) =>
    projectCallOrThrow(p.id, "set_project_dependabot_prs", { on, overrides }, { dependabot_prs: on, dependabot_overrides: overrides });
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
  // A selected clarify item shows its conversation, which the back end starts as soon as the item reaches Clarify. When
  // it has none (its start failed, or the item is from before), one starts on Opus now and shows once the queue lists it.
  const clarifyStarting = briefItem?.state === "clarify" && !clarifyTalk ? briefItem.id : null;
  useEffect(() => {
    if (clarifyStarting === null) return;
    invoke<QueueItem>("open_clarify", { id: clarifyStarting }).then(
      (talk) => (setQueueError(null), setAllQueue((w) => (w.some((i) => i.id === talk.id) ? w : [...w, talk]))),
      (e) => setQueueError(String(e)),
    );
  }, [clarifyStarting]);
  // The tmux session shown below an agent's tab bar (its Terminal tab); null shows the transcript.
  const [paneTerminal, setPaneTerminal] = useState<string | null>(null);
  useEffect(() => setPaneTerminal(null), [view, briefId, showBrief, selectedId, archivedItem]);
  const showPane = async (pane: string) => setPaneTerminal(await invoke<string>("show_pane", { pane }));
  // An agent's page: its transcript, or only its tab bar above its terminal (shown in .panes below).
  const agentPage = (log: ReactNode) => <div className={paneTerminal ? "pane bar-only" : "pane"}>{log}</div>;
  // The project menu's Add items, shared with the buttons shown for an empty project.
  function adds(p: Project) {
    return {
      onAddContexts: (tab: ContextTab = "repo") => setDialog({ kind: "contexts", id: p.id, tab }),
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

  const readOnly = isReadOnly(me);
  return (
    <MeContext.Provider value={me}>
    <ShownPaneContext.Provider value={shownPane}>
    {readOnly && <ReadOnlyBanner me={me} />}
    <div
      className={["app", readOnly && "read-only", guest && "guest", navOpen && "nav-open", queueOpen && "queue-open", queueWidth < QUEUE_BREAKS.hide && "queue-closed", sidebarWidth < SIDEBAR_BREAKS.hide && "sidebar-closed"].filter(Boolean).join(" ")}
      style={{ "--sidebar-w": `${guest || sidebarWidth < SIDEBAR_BREAKS.hide ? 0 : Math.max(sidebarWidth, SIDEBAR_BREAKS.min)}px`, "--queue-w": `${queueWidth}px` } as CSSProperties}
    >
      {!guest && <Sidebar chatFocus={shared.focus} {...{ setupLocked, sidebarRef, closeNav, navOpen, sidebarWidth, setSidebarWidth, creating, setCreating, mutate, stopCreating, newFocus, openAssistant, loadError, projectError, collapsedFailed, seenError, projectList, dragStart, setDrag, dropIndex, endDrag, drag, dragged, dropProject, dragClass, entries, active, archived, busyProjects, toggleAutomatic, context, projectRows, waiting, unread, waitingTargets, selectedId, setSelectedId, view, setView, restoreView, viewLoading, briefId, setBriefId, setShowBrief, briefNext, beforeMetrics, workerRows, agentCounts, endWorker, renameWorker, onPrs, prHere, cloudNote, setDialog, adds, removePath, load, relevantPrsOnly, setRelevantPrsOnly, setPersonas, sessionsFetches, sessionsBusy, archivedOpen, setArchivedOpen, pairOpen, setPairOpen, unarchiveError, unarchive, settingsOpen, setSettingsOpen }} />}
      <MainPane openChat={guest && shared.on ? () => shared.setOpen(true) : undefined} chatButton={phone && shared.on ? <ChatButton unread={shared.unread} open={shared.open} onOpen={() => shared.setOpen(true)} /> : null} {...{ navButtonRef, navOpen, openNav, setSidebarWidth, queueOpen, openQueue, setQueueWidth, view, setView, viewRow, viewSession, terminals, openTerminalLink, context, selected, setSelectedId, projects, projectRows, setupLocked, setup, openNewItem, openTalk, toggleQuality, busyProjects, setAccount, setDependabotPrs, metricsShown, beforeMetrics, dialog, setDialog, dialogProject, closeDialog, sessions, mutate, load, addContexts, startCloud, deleteProject, adds, assistant, assistantShown, assistantError, openAssistant, assistantTerminal, setAssistantTerminal, paneTerminal, setPaneTerminal, showPane, agentPage, briefId, setBriefId, setShowBrief, briefItem, archivedItem, openWorker, workerAsked, projectWorkers, queueError, setQueueError, queueCall, queueBusy, setDeleteItem, setArchiveItem, personas, startConversation }} />
      {queueShown && <QueuePane {...{ context, queueOpen, closeQueue, queueWidth, setQueueWidth, queueHere, queueError, setQueueError, queueListError, personas, briefId, setBriefId, setShowBrief, queueAhead, queuePaused, queueLimit, queueCall, queueBusy, queueAdded, setDeleteItem, setSelectedId, setView, unread, archiveTarget, setArchiveTarget, archivedItem, openArchived, openNewItem }} chat={chatEmbedded && shared.on ? <SharedChat shared={shared} projects={chatProjects} selected={context.id} onProject={openChatProject} /> : null} />}
      {!chatEmbedded && shared.on && <ChatDrawer shared={shared} projects={chatProjects} selected={selectedId} onProject={openChatProject} />}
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
      <DevicePrompt me={me} />
    </div>
    </ShownPaneContext.Provider>
    </MeContext.Provider>
  );
}
