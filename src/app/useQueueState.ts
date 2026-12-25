import { useEffect, useMemo, useRef, useState } from "react";
import { invoke, poll, shown, UNREACHABLE } from "../transport";
import { type ArchiveTarget, type Asked, type FullLimits, hasWorker, type OpenTicketRow, itemTitle, QUEUE_ERROR_EVENT, type QueueBusy, type QueueCall, type QueueItem, type View, withWorkerLocation, type Worker, type WorkerLocation } from "../util";
import { queueLayout } from "./usePhoneDrawers";
import { useOptimisticCall } from "./useOptimisticCall";
import type { OpenArchived } from "../metrics";
import type { ContextTab } from "../dialogs";
import type { Ahead } from "../queue";

// The dialogs, the Archived list and the queue drawer open when the page was last left, so a reload opens them again.
// shortcut: same localStorage store as the selection; unsaved text in a dialog is not kept.
const OPEN_KEY = "openDialogs";
// tab: the Add project context dialog's open tab.
export type Open = { dialog: { kind: "contexts" | "file" | "settings" | "delete" | "archive"; id: string; tab?: ContextTab } | null; settings: boolean; pair: boolean; newItem: "item" | "talk" | null; archived: boolean; queue: boolean };
export function readOpen(): Open {
  const none: Open = { dialog: null, settings: false, pair: false, newItem: null, archived: false, queue: false };
  try {
    const o = JSON.parse(localStorage.getItem(OPEN_KEY) ?? "null");
    return {
      dialog: typeof o?.dialog?.kind === "string" && typeof o.dialog.id === "string" ? o.dialog : null,
      settings: o?.settings === true,
      pair: o?.pair === true,
      newItem: o?.newItem === "item" || o?.newItem === "talk" ? o.newItem : null,
      archived: o?.archived === true,
      queue: o?.queue === true,
    };
  } catch {
    return none;
  }
}

// The queue data a queue command changes: this project's items, every project's items, the pause and the working limit.
export type QueueData = { queue: QueueItem[]; allQueue: QueueItem[]; paused: boolean; limit: [number, number] | null };
type Args = Record<string, unknown>;
type Change = (data: QueueData) => QueueData;

const inBoth = (data: QueueData, f: (items: QueueItem[]) => QueueItem[]) => ({ ...data, queue: f(data.queue), allQueue: f(data.allQueue) });
const removeItem = (id: unknown): Change => (data) => inBoth(data, (items) => items.filter((i) => i.id !== id));
const setItem = (id: unknown, change: Partial<QueueItem>): Change => (data) => inBoth(data, (items) => items.map((i) => (i.id === id ? { ...i, ...change } : i)));

// Item `id` back in triage with no error, as the back end leaves it when its triager is started again (db.rs `start_triage`).
const toTriage = (id: unknown): Change => setItem(id, { state: "triaging", error: null });

// The item `id` moved before the item `before`, or to the end when `before` is null or not in the list.
function moveBefore(items: QueueItem[], id: unknown, before: unknown) {
  const moved = items.find((i) => i.id === id);
  if (!moved) return items;
  const rest = items.filter((i) => i !== moved);
  const at = rest.findIndex((i) => i.id === before);
  return at < 0 ? [...rest, moved] : [...rest.slice(0, at), moved, ...rest.slice(at)];
}

// The change each queue command should make, shown before the queue loads again. Commands not listed change nothing
// that shows until the next load: they only mark what they work on busy.
const EXPECT: Record<string, (args: Args) => Change> = {
  delete_queue_item: (a) => removeItem(a.id),
  retry_queue_item: (a) => toTriage(a.id),
  revise_queue_item: (a) => toTriage(a.id),
  edit_queue_brief: (a) => toTriage(a.id),
  hold_queue_item: (a) => setItem(a.id, { state: "hold" }),
  unhold_queue_item: (a) => setItem(a.id, { state: "queued" }),
  start_queue_item_now: (a) => setItem(a.id, { state: "queued", starting: true }),
  set_queue_item_overnight: (a) => setItem(a.id, { overnight: a.on as boolean }),
  set_queue_item_paused: (a) => setItem(a.id, { paused: a.on as boolean }),
  set_automerge: (a) => setItem(a.id, { automerge: a.on as boolean }),
  set_worker_location: (a) => (data) => inBoth(data, (items) => items.map((i) => (i.id === a.id ? { ...i, text: withWorkerLocation(i.text, a.location as WorkerLocation) } : i))),
  set_queue_item: (a) => setItem(a.id, { [a.field as string]: a.value }),
  rename_queue_item: (a) => setItem(a.id, { description: a.name as string }),
  nest_item: (a) => setItem(a.id, { lead_id: a.lead as number }),
  unnest_item: (a) => setItem(a.id, { lead_id: null }),
  move_queue_item: (a) => (data) => ({ ...data, queue: moveBefore(data.queue, a.id, a.before) }),
  move_queue_item_to_project: (a) => (data) => ({ ...setItem(a.id, { project_id: a.project as string })(data), queue: removeItem(a.id)(data).queue }),
  set_queue_paused: (a) => (data) => ({ ...data, paused: a.on as boolean }),
  set_queue_working_limit: (a) => (data) => ({ ...data, limit: data.limit && [a.n as number, data.limit[1]] }),
};
export const expectedChange = (cmd: string, args: Args): Change | undefined => EXPECT[cmd]?.(args);

// What ending worker `w` should change (terminals.rs `end_agent`): a conversation is archived, a working item goes to
// Stopped, and an item waiting on its checks keeps waiting without its worker. Each leaves the Agents list, which
// shows only workers with a pane.
export const endWorkerChange = (w: QueueItem): Change =>
  w.state === "talking" ? removeItem(w.id) : setItem(w.id, w.state === "working" ? { state: "stopped", worker_pane: null } : { worker_pane: null });

// What a queue command works on: its item, else its project.
export const busyKey = (args: Args) => (args.id !== undefined ? String(args.id) : `project:${args.project}`);

// The items with a command running, by id, and whether one runs on project `project`.
export function queueBusy(busy: ReadonlyMap<string, string>, project: string | null): QueueBusy {
  const items = new Map<number, string>();
  for (const [key, cmd] of busy) if (!key.startsWith("project:")) items.set(Number(key), cmd);
  return { items, project: busy.has(`project:${project}`) };
}

// Saves which dialogs and panels are open, so a reload opens them again. The queue drawer counts only in the layout
// that has one. Storage that refuses the write leaves them unsaved.
function useSaveOpen({ dialog, settings, pair, newItem, archived, queue }: Open) {
  useEffect(() => {
    try {
      const open: Open = { dialog, settings, pair, newItem, archived, queue: queue && queueLayout.matches };
      localStorage.setItem(OPEN_KEY, JSON.stringify(open));
    } catch {}
  }, [dialog, settings, pair, newItem, archived, queue]);
}

// What one load of project `project`'s queue returns: its items, the project ahead of it, every project's items, its
// pause, its working limit and the limits that are full.
type QueueLoad = [QueueItem[], Ahead | null, QueueItem[], boolean, [number, number], FullLimits];

// Loads project `project`'s queue while the window shows, then every 2 seconds, and again from the start when `reload`
// changes. `started` numbers each load as it starts; `landed` gets its data and number, `failed` the error's message,
// except when the Mac cannot be reached. Nothing is reported once the project changes or the queue closes.
function usePollQueue(project: string | null, reload: number, on: { started: () => number; landed: (data: QueueLoad, load: number) => void; failed: (message: string) => void }) {
  useEffect(() => {
    if (!project) return;
    let stopped = false;
    let timer: ReturnType<typeof setTimeout>;
    const load = async () => {
      try {
        await shown();
        const loadNumber = on.started();
        const data = await Promise.all([
          poll<QueueItem[]>("list_queue", { project }),
          poll<Ahead | null>("queue_ahead", { project }),
          poll<QueueItem[]>("list_all_queue"),
          poll<boolean>("queue_paused", { project }),
          poll<[number, number]>("queue_working_limit", { project }),
          poll<FullLimits>("queue_full_limits", { project }),
        ]);
        if (!stopped) on.landed(data, loadNumber);
      } catch (e) {
        if (!stopped && e !== UNREACHABLE) on.failed(String(e));
      }
      if (!stopped) timer = setTimeout(load, 2000);
    };
    load();
    return () => {
      stopped = true;
      clearTimeout(timer);
    };
  }, [project, reload]);
}

// A clarify item's conversation, which puts the triager's questions to the user: selecting the item shows it.
function findClarifyTalk(item: QueueItem | undefined, workers: QueueItem[]) {
  if (item?.state !== "clarify") return undefined;
  return workers.find((w) => w.state === "talking" && w.parent_id === item.id && w.spawn_kind === "clarify");
}

// The worker the opened item `id` shows: the worker itself, the item's clarify conversation, or the item while it works,
// also when its project's queue is not loaded yet.
function findOpenWorker(id: number | null, item: QueueItem | undefined, clarifyTalk: QueueItem | undefined, workers: QueueItem[]) {
  return workers.find((i) => i.id === id) ?? clarifyTalk ?? (item && hasWorker(item) ? item : undefined);
}

// The ticket's own worker or its clarify conversation, else its pull request; only an agent with a pane open has a row.
function findOpenTicketRow(item: QueueItem | undefined, clarifyTalk: QueueItem | undefined, workers: QueueItem[]): OpenTicketRow {
  const worker = [workers.find((w) => w.id === item?.id), clarifyTalk].find((w) => w?.worker_pane);
  if (worker) return { worker: worker.id };
  if (item?.pr_number && item.pr_folder) return { pr: { number: item.pr_number, cwd: item.pr_folder } };
  return {};
}

// A Claude Code dialog in worker pane `pane`, such as a choice of model, which its transcript never holds: asked every
// 2 seconds, null while there is none or no pane. An answer that comes after the pane changed is dropped.
function useWorkerAsked(pane: string | null | undefined) {
  const [asked, setAsked] = useState<Asked | null>(null);
  useEffect(() => {
    setAsked(null);
    if (!pane) return;
    let stopped = false;
    const load = () => invoke<Asked | null>("pane_dialog", { pane }).then((a) => !stopped && setAsked(a), () => {});
    load();
    const timer = setInterval(load, 2000);
    return () => {
      stopped = true;
      clearInterval(timer);
    };
  }, [pane]);
  return asked;
}

export function useQueueState({ wasOpen, savedBrief, dialog, settingsOpen, pairOpen, archivedOpen, queueOpen, view, selectedId, contextId }: {
  wasOpen: Open;
  // The queue item open when the app last ran, opened again at start.
  savedBrief: number | null;
  dialog: Open["dialog"];
  settingsOpen: boolean;
  pairOpen: boolean;
  archivedOpen: boolean;
  queueOpen: boolean;
  view: View | null;
  selectedId: string | null;
  contextId: string | null;
}) {
  // The selected project's queue, loaded every 2 seconds, and the item whose brief the middle pane shows.
  const [loadedQueue, setLoadedQueue] = useState<QueueItem[]>([]);
  const [queueListError, setQueueListError] = useState<string | null>(null);
  const [queueError, setQueueError] = useState<string | null>(null);
  const [queueReload, setQueueReload] = useState(0);
  const [briefId, setBriefId] = useState<number | null>(savedBrief);
  // A working item's Brief button shows its brief instead of its worker's page.
  const [showBrief, setShowBrief] = useState(false);
  // Every project's queue items; those being worked on (`workers`) are listed in the Agents panel.
  const [loadedAll, setAllQueue] = useState<QueueItem[]>([]);
  // The project higher in the list whose queue must empty before this one's starts, and its item count.
  const [queueAhead, setQueueAhead] = useState<Ahead | null>(null);
  const [loadedPaused, setLoadedPaused] = useState(false);
  const [loadedLimit, setLoadedLimit] = useState<[number, number] | null>(null);
  // The limits that keep this project's queued items from starting, for the sad pandas on Todo's heading.
  const [queueFull, setQueueFull] = useState<FullLimits | null>(null);
  // What the queue shows: the last load, with the changes of the commands since then.
  const loaded = useMemo<QueueData>(() => ({ queue: loadedQueue, allQueue: loadedAll, paused: loadedPaused, limit: loadedLimit }), [loadedQueue, loadedAll, loadedPaused, loadedLimit]);
  const optimistic = useOptimisticCall(loaded, { onSuccess: () => setQueueError(null), onError: setQueueError, reload: () => setQueueReload((n) => n + 1) });
  const { queue, allQueue, paused: queuePaused, limit: queueLimit } = optimistic.shown;
  const busy = useMemo(() => queueBusy(optimistic.busy, contextId), [optimistic.busy, contextId]);
  const workers = useMemo(() => allQueue.filter((i) => ["working", "checks", "review", "talking"].includes(i.state)), [allQueue]);
  const [newItemOpen, setNewItemOpen] = useState(wasOpen.newItem);
  useSaveOpen({ dialog, settings: settingsOpen, pair: pairOpen, newItem: newItemOpen, archived: archivedOpen, queue: queueOpen });
  const openNewItem = () => (setQueueError(null), setNewItemOpen("item"));
  // The keyboard shortcuts' effect has empty deps, so it reads the current opener through a ref. talk: the New chat dialog.
  const openNewItemRef = useRef<(talk?: boolean) => void>(() => {});
  const openTalk = () => (setQueueError(null), setNewItemOpen("talk"));
  const [deleteItem, setDeleteItem] = useState<QueueItem | null>(null);
  const [archiveItem, setArchiveItem] = useState<QueueItem | null>(null);
  const [archiveTarget, setArchiveTarget] = useState<ArchiveTarget | null>(null);
  // The archived item the middle pane shows, opened from the queue's Archive. An open brief or worker, or another
  // project or view, closes it; opening it closes the brief.
  const [archivedItem, setArchivedItem] = useState<OpenArchived | null>(null);
  const openArchived = (o: OpenArchived) => (setBriefId(null), setArchivedItem(o));
  const closeArchived = () => setArchivedItem(null);
  useEffect(() => void (briefId !== null && setArchivedItem(null)), [briefId]);
  // The brief a queue item link in a terminal opens once its project is selected; otherwise a project or view change closes the brief.
  const briefNext = useRef<number | null>(savedBrief);
  // The page the Metrics view returns to when closed.
  const beforeMetrics = useRef<{ project: string | null; view: View | null } | null>(null);
  // Metrics hide the queue, unless a queue item or worker took the main pane meanwhile.
  const metricsShown = !!view?.metrics && briefId === null && archivedItem === null;
  // The archived item a step back or forward opens with its project or view, as briefNext does for a brief.
  const archivedNext = useRef<OpenArchived | null>(null);
  useEffect(() => {
    setArchivedItem(archivedNext.current);
    archivedNext.current = null;
    setBriefId(briefNext.current);
    briefNext.current = null;
  }, [selectedId, view]);
  // Another project's pause and pandas must not show, even for a moment, before this project's state loads.
  useEffect(() => (setQueueError(null), setLoadedPaused(false), setQueueFull(null)), [contextId]);
  // Errors from outside the queue column, such as a fix the app queued on its own.
  useEffect(() => {
    const reported = (e: Event) => setQueueError((e as CustomEvent<string>).detail);
    addEventListener(QUEUE_ERROR_EVENT, reported);
    return () => removeEventListener(QUEUE_ERROR_EVENT, reported);
  }, []);
  usePollQueue(contextId, queueReload, {
    started: optimistic.loadStarted,
    landed: ([q, a, w, p, l, f], loadNumber) => (setLoadedQueue(q), setQueueAhead(a), setAllQueue(w), setLoadedPaused(p), setLoadedLimit(l), setQueueFull(f), setQueueListError(null), optimistic.loadLanded(loadNumber)),
    failed: (message) => setQueueListError(`The queue could not be loaded: ${message}`),
  });
  const queueHere = queue.filter((i) => i.project_id === contextId);
  const briefItem = queueHere.find((i) => i.id === briefId);
  const clarifyTalk = findClarifyTalk(briefItem, workers);
  const openWorker = showBrief ? undefined : findOpenWorker(briefId, briefItem, clarifyTalk, workers);
  const workerAsked = useWorkerAsked(openWorker?.worker_pane);
  // Null while no ticket is open. A conversation opened from the sidebar is in no project's queue but is its own row.
  const openTicketRow = briefId === null ? null : findOpenTicketRow(briefItem ?? allQueue.find((i) => i.id === briefId), clarifyTalk, workers);
  const projectWorkers = workers.filter((w) => w.project_id === selectedId);
  // Each project's running workers and conversations, counted apart: the robot heads and speech bubbles beside its name.
  const agentCounts = new Map<string, { workers: number; githubWorkers?: number; conversations: number }>();
  for (const w of workers) {
    if (!w.worker_pane) continue;
    const counts = agentCounts.get(w.project_id) ?? { workers: 0, conversations: 0 };
    if (w.state === "talking") counts.conversations += 1;
    else counts.workers += 1;
    if (w.agent_on_github) counts.githubWorkers = (counts.githubWorkers ?? 0) + 1;
    agentCounts.set(w.project_id, counts);
  }
  const workerRows: Worker[] = workers.filter((w) => w.project_id === contextId).map((w) => ({ ...w, label: (w.state !== "talking" && w.branch) || itemTitle(w) }));
  // Runs a queue command, showing the change it should make at once, then loads the queue again; false, with the error
  // shown, if it failed or a command already runs on its item or project.
  const queueCall: QueueCall = (cmd, args) => optimistic.run({ cmd, args, key: busyKey(args), expect: expectedChange(cmd, args) });
  // Ends worker `w`, taking it off the Agents list at once; a failure puts it back and shows in the queue's error line.
  const endWorker = (w: QueueItem) => void optimistic.run({ cmd: "end_agent", args: { pane: w.worker_pane }, key: String(w.id), expect: endWorkerChange(w) });
  // Names a conversation; an empty name goes back to the first line of its opening message. Resolves with the error, or
  // null once it is saved, for the name field to show.
  const renameWorker = async (w: QueueItem, name: string) => {
    let error: string | null = null;
    const args = { id: w.id, name: name.trim() };
    await optimistic.run({ cmd: "rename_queue_item", args, key: String(w.id), expect: expectedChange("rename_queue_item", args), onError: (e) => (error = e) });
    return error;
  };
  return { queueError, setQueueError, queueListError, briefId, setBriefId, showBrief, setShowBrief, allQueue, setAllQueue, workers, queueAhead, queuePaused, queueLimit, queueFull, newItemOpen, setNewItemOpen, openNewItem, openNewItemRef, openTalk, deleteItem, setDeleteItem, archiveItem, setArchiveItem, archiveTarget, setArchiveTarget, archivedItem, openArchived, closeArchived, briefNext, archivedNext, beforeMetrics, metricsShown, queueHere, briefItem, clarifyTalk, openWorker, openTicketRow, workerAsked, projectWorkers, workerRows, agentCounts, queueCall, queueBusy: busy, endWorker, renameWorker };
}
