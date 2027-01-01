import { useCallback, useEffect, useRef, useState, useSyncExternalStore, type CSSProperties, type ReactNode } from "react";
import { invoke, isRemote, shown } from "./transport";
import { collapsedError, focusMessageBox, type Persona, type Project, type PullRequest, QUEUE_BREAKS, type QueueItem, type Row, type Session, SIDEBAR_BREAKS, subscribeCollapsed, usePhone, useRefocus, unreadKey, type View, workPersonas } from "./util";
import { type Settings } from "./settings";
import { ArchiveItemDialog, DeleteItemDialog, NewItemDialog } from "./queue";
import { type ContextProgress, type ContextTab, type ContextToAdd, DevicePrompt } from "./dialogs";
import { isReadOnly, MeContext, useWhoami } from "./sharing";
import { ChatButton, ChatDrawer, SharedChat, type ShownPane, ShownPaneContext, useSharedChat } from "./chat";
import { ReadOnlyBanner } from "./readonly";
import { type Open, readOpen, useQueueState } from "./app/useQueueState";
import { queueLayout, usePhoneDrawers } from "./app/usePhoneDrawers";
import { useSessions } from "./app/useSessions";
import { useProjectDrag } from "./app/useProjectDrag";
import { useWaiting } from "./app/useWaiting";
import { setChimesOn } from "./app/useChimes";
import { setWorkView } from "./project/workView";
import { applyTheme } from "./settings/theme";
import { type Swept, usePrSweep } from "./app/usePrSweep";
import { openTab } from "./app/openTab";
import { useChatSwitch } from "./app/useChatSwitch";
import { useNotificationTargets } from "./app/useNotificationTargets";
import { blockDefaultContextMenu } from "./contextMenu";
import { ProjectSwitcher } from "./app/ProjectSwitcher";
import { Sidebar } from "./app/Sidebar";
import { InboxPage } from "./inbox/InboxPage";
import type { Conversation } from "./inbox/types";
import { usePolled } from "./inbox/usePolled";
import { useShortcuts } from "./app/useShortcuts";
import { toggleChat } from "./app/toggleChat";
import { useSetupCheck } from "./app/useSetupCheck";
import { useSavedView } from "./app/useSavedView";
import { usePageHistory } from "./app/usePageHistory";
import { useProjectCommands } from "./app/useProjectCommands";
import { issueReport } from "./app/issueReport";
import { MainPane } from "./app/MainPane";
import { reloadJiraLists } from "./jira/jira";
import { QueuePane } from "./app/QueuePane";
import { paneTicketLink } from "./app/openTicketLink";
import { FindBar } from "./app/FindBar";
import { PRODUCTION_QUALITY_KEY, readIds, readSelection } from "./app/storedSelection";
import { pickSoleTarget } from "./waiting";
import { shownTicket } from "./app/shownTicket";
import { FollowLayer } from "./follow/FollowLayer";
import { useFollowedState } from "./follow/screenStates";
import { isFollowing } from "./follow/session";
import { useFollowedPage } from "./app/useFollowedPage";

export default function App() {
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
  const [archivedOpen, setArchivedOpen] = useFollowedState("archived-projects", wasOpen.archived, { ownerOnly: true });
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
  const [sessions, setSessions] = useState<Session[]>([]);
  const [sessionsFetches, setSessionsFetches] = useState(0);
  // Calls answered, so overlapping calls (the 5 s poll and refreshes after actions) count as in flight until all answer.
  const [sessionsDone, setSessionsDone] = useState(0);
  const sessionsBusy = sessionsDone < sessionsFetches;
  const [tmuxSessions, setTmuxSessions] = useState<string[]>([]);
  // The project whose Add project context, project settings or delete dialog is open.
  const [dialog, setDialog] = useState<Open["dialog"]>(wasOpen.dialog);
  const [settingsOpen, setSettingsOpen] = useState(wasOpen.settings);
  // 0 while the find bar is closed; otherwise counts Cmd/Ctrl+F presses.
  const [findFocus, setFindFocus] = useState(0);
  const setupCheck = useSetupCheck({ selectedId, setSettingsOpen });
  const { setup, setupLocked } = setupCheck;
  const [pairOpen, setPairOpen] = useState(wasOpen.pair);
  const [personas, setPersonas] = useState<Persona[] | null>(null);
  // Settings' Show system project: whether the hidden System project is listed with the others.
  const [showSystem, setShowSystem] = useState(false);
  // Settings' Show keyboard shortcuts on buttons: whether New chat and New item show their keys.
  const [showShortcuts, setShowShortcuts] = useState(true);
  const applySettings = (s: Settings) => {
    setPersonas(workPersonas(s.personas.personas));
    setShowSystem(s.show_system_project);
    setShowShortcuts(s.show_shortcuts);
  };
  const [view, setView] = useState<View | null>(saved.view);
  const newFocus = useRefocus();
  const [switcherOpen, setSwitcherOpen] = useState(false);
  // Whether the Cmd+Shift+F dialog is open: a new queue item for the Harness project, whichever project is selected.
  const [harnessItemOpen, setHarnessItemOpen] = useState(false);
  // Read by the keyboard shortcut, whose listener is set up once.
  const openHarnessItemRef = useRef<() => void>(() => {});
  const toggleChatRef = useRef<() => void>(() => {});
  // An invited guest has no sidebar and reads only the open chat's projects, every project the server gives for an All
  // chat (useChatSwitch).
  const guest = me.access === "guest";
  const drawers = usePhoneDrawers({ saved, wasOpen, selectedId });
  const { navOpen, contextId, sidebarRef, navNow, queueOpen, queueAdded, setQueueAdded, sidebarWidth, setSidebarWidth, queueWidth, setQueueWidth, closeNav, openQueue, closeQueue, goBack, goForward } = drawers;

  const { queueError, setQueueError, queueListError, briefId, setBriefId, showBrief, setShowBrief, allQueue, setAllQueue, workers, queueAhead, queuePaused, queueLimit, queueFull, newItemOpen, setNewItemOpen, openNewItem, openNewItemRef, openTalk, deleteItem, setDeleteItem, archiveItem, setArchiveItem, archiveTarget, setArchiveTarget, archivedItem, openArchived, closeArchived, briefNext, archivedNext, beforeMetrics, metricsShown, queueHere, briefItem, clarifyTalk, openWorker, openTicketRow, workerAsked, projectWorkers, workerRows, agentCounts, queueCall: callQueue, queueBusy, endWorker, renameWorker } = useQueueState({ wasOpen, savedBrief: saved.brief, dialog, settingsOpen, pairOpen, archivedOpen, queueOpen, view, selectedId, contextId });
  // Opens a queue item in the middle pane. An open PR, file or artifact view is dropped, so the sidebar stops
  // highlighting it; briefNext keeps the view change from closing the item again.
  const openBrief = (id: number, brief = false) => {
    if (view) {
      briefNext.current = id;
      setView(null);
    }
    setBriefId(id);
    setShowBrief(brief);
  };

  useShortcuts({
    setupLocked,
    guest,
    openSettings: () => setSettingsOpen(true),
    openNewItem: (talk) => openNewItemRef.current(talk),
    openHarnessItem: () => openHarnessItemRef.current(),
    openFind: () => setFindFocus((n) => n + 1),
    openSwitcher: () => setSwitcherOpen(true),
    toggleChat: () => toggleChatRef.current(),
    goBack,
    goForward,
  });
  useEffect(() => blockDefaultContextMenu(), []);

  // A saved view filled in on its own completes the page shown, so it amends that page's history entry.
  const fillView: typeof setView = (v) => (drawers.pageHistory.amendPage(), setView(v));
  const { viewLoading, restoreView } = useSavedView({ saved, selectedId, view, briefId, setView: fillView });
  usePageHistory({ pageHistory: drawers.pageHistory, page: { project: selectedId, view, brief: briefId, showBrief, archived: archivedItem }, briefNext, archivedNext, viewLoading, setSelectedId, setView, setBriefId, setShowBrief, openArchived, closeArchived });

  useEffect(() => {
    invoke<Settings>("get_settings").then((s) => {
      applySettings(s);
      setChimesOn(s.chimes);
      setWorkView(s.work_view);
      applyTheme(s.theme);
    }, () => {});
    // The per-project ids of the "Only Relevant PRs" menu switch an older version kept.
    try {
      localStorage.removeItem("worktreePrsOnly");
    } catch {}
  }, []);

  const projectCommands = useProjectCommands({ reload: () => void Promise.all([load(), loadTmux()]) });
  const { projects, setLoadedProjects, busyProjects, loadStarted, loadLanded, projectError, unarchiveError, unarchive, toggleAutomatic } = projectCommands;
  const { loadSessions, loadTmux, loads, load } = useSessions({ setSessionsFetches, setSessions, setSessionsDone, setTmuxSessions, setProjects: setLoadedProjects, setDialog, setLoadError, loadStarted, loadLanded });
  // A queue command; pausing or resuming a queue also lists the projects again, for the pause icon in the sidebar.
  const queueCall: typeof callQueue = async (cmd, args) => {
    const ok = await callQueue(cmd, args);
    if (ok && cmd === "set_queue_paused") void load();
    return ok;
  };

  // Archives an item, leaving its brief if it is the one open; false when the archive failed.
  const archiveItemNow = async (item: { id: number }, closePr: boolean) => {
    const ok = await queueCall("archive_item", { id: item.id, closePr });
    if (ok && briefId === item.id) setBriefId(null);
    return ok;
  };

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

  // Adds one context to the project without loading the projects again: a repository is cloned first. The error, or null.
  async function addContext(p: Project, item: ContextToAdd): Promise<string | null> {
    try {
      const path = item.kind === "repo" ? await invoke<string>("clone_repo", { id: p.id, repo: item.value }) : item.value;
      await invoke<boolean>("add_project_context", { id: p.id, path, dependabot: item.dependabot });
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

  // The projects that can be selected: the hidden System project too, though it is in no list unless Settings' Show
  // system project is on, so its conversations open from the Slack tab and from notifications.
  const live = projects.filter((p) => !p.archived);
  const visible = projects.filter((p) => !p.hidden || showSystem);
  const active = visible.filter((p) => !p.archived);
  const archived = visible.filter((p) => p.archived);

  const { entries, drag, setDrag, dragStart, dragged, projectList, dragClass, dropIndex, endDrag, dropProject } = useProjectDrag({ projects, active, loads, setProjects: setLoadedProjects, setLoadError, load });
  const selected = live.find((p) => p.id === selectedId);
  // The project the queue and the project buttons act on.
  const context = selected;
  openNewItemRef.current = (talk) => {
    if (!context || newItemOpen || harnessItemOpen || setupLocked) return;
    if (talk) openTalk();
    else openNewItem();
  };
  // The project holding Harness's own checkout, found as src-tauri/src/startup.rs does; the project's name can change.
  const harness = live.find((p) => p.project_contexts.some((f) => /(^|\/)harness(-harness)?$/.test(f.path.replace(/\/+$/, ""))));
  openHarnessItemRef.current = () => {
    if (!harness || newItemOpen || harnessItemOpen || setupLocked) return;
    setQueueError(null);
    setHarnessItemOpen(true);
  };
  const dialogProject = active.find((p) => p.id === dialog?.id);
  // The project's own row first, then the sessions an older version started per folder while they run, then
  // hand-linked running sessions. A row's tmux session matches the Claude session in it. A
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
    const own: Row = { key: "project", project: true, tmux: null, cwds: p.project_contexts.map((f) => f.path) };
    const linked = sessions
      .flatMap((s): Row[] =>
        !claimed.has(s) && s.bridgeSessionId && p.session_ids.includes(s.bridgeSessionId)
          ? [{ key: s.bridgeSessionId, session: s, tmux: s.tmuxSession, cwds: [s.cwd] }]
          : [],
      );
    return [own, ...old, ...linked];
  }
  const { waitingTargets, waiting, unread, seenError, prHere } = useWaiting({ projects, projectRows, selectedId, swept, allQueue, workers, active, briefId, view });
  // The same red count as each project's in the sidebar, added up, for the buttons that bring the sidebar back.
  const waitingTotal = active.reduce((sum, p) => {
    const { questions, prs } = waiting(p);
    return sum + questions + prs;
  }, 0);
  const { projectsLoaded } = usePrSweep({ projects, active, allQueue, selectedId, projectRows, setSwept });
  const phone = usePhone();
  // The queue column, and on a desktop the chat under it.
  const queueShown = !!context && !setup && !metricsShown;
  const chatEmbedded = queueShown && !phone;
  const shared = useSharedChat(me, chatEmbedded, openQueue, closeQueue, workers);
  toggleChatRef.current = () => toggleChat({ on: shared.on, embedded: chatEmbedded, narrow: queueLayout.matches, queueOpen, queueClosed: queueWidth < QUEUE_BREAKS.hide, drawerOpen: shared.open, setDrawerOpen: shared.setOpen, fold: shared.fold, openQueue, showQueue: () => setQueueWidth(500) });
  const shownPane = useState<ShownPane | null>(null);
  const chatProjects = active.map((p) => ({ id: p.id, name: p.name }));
  const slackProjects = visible.map((p) => ({ id: p.id, name: p.name, archived: p.archived }));
  const openChatProject = (id: string) => {
    setSelectedId(id);
    setView(null);
    restoreView(id);
  };
  // Selecting another project replaces the old one's page, brief and terminal with its own last view, or on a desktop
  // opens the one question, PR or brief waiting in it. On a phone the menu stays open, showing the project's rows, and
  // nothing is opened for the user; the last view loads behind the menu, unless it is an unread session, which opening
  // would mark read.
  const selectProject = (p: Project) => {
    if (p.id === selectedId) return;
    const target = phone ? null : pickSoleTarget(waitingTargets(p), [...unread(p)]);
    setSelectedId(p.id);
    if (target === null) {
      setView(null);
      const unreadKeys = unread(p);
      restoreView(p.id, phone ? (v) => v.pr === undefined && v.file === undefined && v.artifact === undefined && unreadKeys.has(unreadKey.session(v.session)) : undefined);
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
  };
  const { folded, toggleFolded } = useChatSwitch({ tab: projectsLoaded ? openTab(shared, guest) : null, guest, active, allQueue, selectedId, view, briefId, showBrief, briefNext, viewLoading, setSelectedId, setView, setBriefId, setShowBrief, closeArchived, openChatProject });
  const { terminals, viewRow, viewSession, openTerminalLink } = useNotificationTargets({ projectsLoaded, active: live, selected, selectedId, view, allQueue, projectRows, viewLoading, briefNext, navNow, restoreView, setSelectedId, setView, setBriefId, setShowBrief, setArchiveTarget, openQueue, closeQueue });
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
  const reportIssue = issueReport({ load, briefNext, setAllQueue, setSelectedId, setView, setBriefId, setShowBrief, setQueueError, closeNav });
  // A selected clarify item shows its conversation, which the back end starts as soon as the item reaches Clarify. When
  // it has none (its start failed, or the item is from before), one starts on Opus now and shows once the queue lists it.
  const clarifyStarting = briefItem?.state === "clarify" && !clarifyTalk ? briefItem.id : null;
  useEffect(() => {
    if (clarifyStarting === null || isFollowing()) return;
    invoke<QueueItem>("open_clarify", { id: clarifyStarting }).then(
      (talk) => (setQueueError(null), setAllQueue((w) => (w.some((i) => i.id === talk.id) ? w : [...w, talk]))),
      (e) => setQueueError(String(e)),
    );
  }, [clarifyStarting]);
  // The tmux session shown below an agent's tab bar (its Terminal tab); null shows the transcript.
  const [paneTerminal, setPaneTerminal] = useState<string | null>(null);
  useEffect(() => setPaneTerminal(null), [view, briefId, showBrief, selectedId, archivedItem]);
  useFollowedPage({ selectedId, view, briefId, showBrief, archivedItem, paneTerminal, allQueue, viewLoading, briefNext, dialogs: { settings: settingsOpen, pair: pairOpen, switcher: switcherOpen, project: dialog, newItem: newItemOpen, deleteItem, archiveItem }, setSelectedId, setView, setBriefId, setShowBrief, setArchiveTarget, closeArchived, setPaneTerminal, setSettingsOpen, setPairOpen, setSwitcherOpen, setDialog, setNewItemOpen, setDeleteItem, setArchiveItem });
  const showPane = async (pane: string) => setPaneTerminal(await invoke<string>("show_pane", { pane }));
  // An agent's page: its transcript, or only its tab bar above its terminal (shown in .panes below).
  const agentPage = (log: ReactNode) => <div className={paneTerminal ? "pane bar-only" : "pane"}>{log}</div>;
  // The project menu's Add items, shared with the buttons shown for an empty project.
  function adds(p: Project) {
    return {
      onAddContexts: (tab: ContextTab = "repo") => setDialog({ kind: "contexts", id: p.id, tab }),
    };
  }

  const ticket = context ? shownTicket({ briefId, archivedItem, workers, view, project: context, items: queueHere, swept }) : null;
  const readOnly = isReadOnly(me);
  const [inboxOpen, setInboxOpen] = useState(false);
  const closeInbox = useCallback(() => setInboxOpen(false), []);
  const [inboxConversations, reloadInbox] = usePolled<Conversation[]>("inbox_conversations", {}, inboxOpen ? 1500 : 5000);
  const inbox = { conversations: inboxConversations ?? [], open: inboxOpen, toggle: () => (setInboxOpen(!inboxOpen), closeNav()) };
  // Opening anything else from the sidebar leaves the inbox.
  useEffect(closeInbox, [closeInbox, selectedId, view, briefId]);
  useEffect(() => {
    // Also a click on the page already open behind it.
    const onClick = (e: MouseEvent) => (e.target as Element).closest?.("#nav .list") && closeInbox();
    document.addEventListener("click", onClick);
    return () => document.removeEventListener("click", onClick);
  }, [closeInbox]);
  return (
    <MeContext.Provider value={me}>
    <ShownPaneContext.Provider value={shownPane}>
    {readOnly && <ReadOnlyBanner me={me} />}
    <div
      className={["app", readOnly && "read-only", guest && "guest", navOpen && "nav-open", queueOpen && "queue-open", queueWidth < QUEUE_BREAKS.hide && "queue-closed", sidebarWidth < SIDEBAR_BREAKS.hide && "sidebar-closed"].filter(Boolean).join(" ")}
      style={{ "--sidebar-w": `${guest || sidebarWidth < SIDEBAR_BREAKS.hide ? 0 : Math.max(sidebarWidth, SIDEBAR_BREAKS.min)}px`, "--queue-w": `${queueWidth}px` } as CSSProperties}
    >
      {!guest && <Sidebar inbox={inbox} chatFocus={shared.focus} slack={shared.showing ? { threads: shared.slack.threads, current: shared.slack.current, open: shared.openSlack } : undefined} {...{ setupLocked, sidebarRef, closeNav, navOpen, sidebarWidth, setSidebarWidth, creating, setCreating, mutate, stopCreating, newFocus, loadError, projectError, collapsedFailed, seenError, projectList, dragStart, setDrag, dropIndex, endDrag, drag, dragged, dropProject, dragClass, entries, active, archived, busyProjects, toggleAutomatic, context, projectRows, waiting, unread, selectedId, setSelectedId, selectProject, folded, toggleFolded, view, setView, briefId, openTicketRow, openBrief, beforeMetrics, workerRows, agentCounts, endWorker, renameWorker, onPrs, prHere, setDialog, adds, removePath, load, applySettings, sessionsFetches, sessionsBusy, archivedOpen, setArchivedOpen, pairOpen, setPairOpen, unarchiveError, unarchive, settingsOpen, setSettingsOpen, reportIssue }} />}
      <MainPane openChat={guest && shared.on ? () => shared.setOpen(true) : undefined} chatButton={phone && shared.on ? <ChatButton unread={shared.unreadConversations} open={shared.open} onOpen={() => shared.setOpen(true)} /> : null} collabUnread={chatEmbedded && shared.on ? shared.unreadConversations : 0} projectDialog={{ dialog, setDialog, dialogProject, closeDialog, mutate, load, addContexts, deleteProject }}
        queue={{ openNewItem, openTalk, metricsShown, beforeMetrics, briefId, setBriefId, setShowBrief, briefItem, archivedItem, openWorker, workerAsked, projectWorkers, allQueue, queueError, setQueueError, queueCall, queueBusy, setDeleteItem, setArchiveItem }}
        {...{ waitingTotal, drawers, view, setView, viewRow, viewSession, terminals, openTerminalLink, context, selected, setSelectedId, projects: visible, projectRows, setupCheck, projectCommands, paneTerminal, setPaneTerminal, showPane, agentPage, personas, startConversation, showShortcuts }}
      />
      {queueShown && <QueuePane ticket={ticket} openLink={paneTicketLink({ openWorker, ticket, briefId, briefItem, archivedItem, metricsShown, view })} {...{ context, queueOpen, closeQueue, queueWidth, setQueueWidth, queueHere, queueError, setQueueError, queueListError, setBriefId, setShowBrief, queueAhead, queuePaused, queueLimit, queueFull, queueCall, queueBusy, queueAdded, setDeleteItem, setArchiveItem, archiveItemNow, setSelectedId, setView, openBrief, unread, archiveTarget, setArchiveTarget, archivedItem, openArchived, openNewItem, showShortcuts }} chat={chatEmbedded && shared.on ? <SharedChat shared={shared} projects={chatProjects} slackProjects={slackProjects} selected={context.id} onProject={openChatProject} /> : null} />}
      {!chatEmbedded && shared.on && <ChatDrawer shared={shared} projects={chatProjects} slackProjects={slackProjects} selected={selectedId} onProject={openChatProject} />}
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
      {harness && harnessItemOpen && (
        <NewItemDialog
          project={harness.id}
          name={harness.name}
          talk={false}
          error={queueError}
          onAdd={async (text, images) => {
            const ok = await queueCall("add_queue_item", { project: harness.id, text, images });
            if (ok && harness.id === context?.id) {
              if (queueLayout.matches) openQueue();
              setQueueAdded((n) => n + 1);
            }
            return ok;
          }}
          onClose={() => setHarnessItemOpen(false)}
        />
      )}
      {deleteItem && (
        <DeleteItemDialog
          item={deleteItem}
          error={queueError}
          onDelete={async () => {
            const ok = await queueCall("delete_queue_item", { id: deleteItem.id });
            // Its Jira issue has no ticket any more, so the sidebar lists it again.
            if (ok && deleteItem.jira_url) reloadJiraLists();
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
          onArchive={(closePr) => archiveItemNow(archiveItem, closePr)}
          onClose={() => setArchiveItem(null)}
        />
      )}
      {switcherOpen && (
        <ProjectSwitcher
          projects={active}
          currentId={selectedId}
          counts={(p) => {
            const { questions, prs } = waiting(p);
            return { actions: questions + prs, unread: unread(p).size };
          }}
          onPick={(id) => {
            const p = active.find((p) => p.id === id);
            if (!p) return;
            selectProject(p);
            closeNav();
          }}
          onClose={() => setSwitcherOpen(false)}
        />
      )}
      {findFocus > 0 && <FindBar focus={findFocus} onClose={() => setFindFocus(0)} />}
      {inboxOpen && <InboxPage conversations={inbox.conversations} reload={reloadInbox} onClose={closeInbox} />}
      <DevicePrompt me={me} />
      <FollowLayer />
    </div>
    </ShownPaneContext.Provider>
    </MeContext.Provider>
  );
}
export { FindBar } from "./app/FindBar";
