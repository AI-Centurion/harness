import { useEffect, useMemo, useRef, useState } from "react";
import { invoke, poll, shown, UNREACHABLE } from "../transport";
import { type ArchiveTarget, type Asked, hasWorker, itemTitle, type QueueCall, type QueueItem, type View, type Worker } from "../util";
import { queueLayout } from "./usePhoneDrawers";
import type { OpenArchived } from "../metrics";

// The dialogs, the Archived list and the queue drawer open when the page was last left, so a reload opens them again.
// shortcut: same localStorage store as the selection; unsaved text in a dialog is not kept.
const OPEN_KEY = "openDialogs";
export type Open = { dialog: { kind: "repo" | "folder" | "file" | "connect" | "cloud" | "settings" | "delete" | "archive"; id: string } | null; settings: boolean; pair: boolean; newItem: "item" | "talk" | null; archived: boolean; queue: boolean };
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

export function useQueueState({ wasOpen, dialog, settingsOpen, pairOpen, archivedOpen, queueOpen, view, selectedId, contextId }: {
  wasOpen: Open;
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
  const [queue, setQueue] = useState<QueueItem[]>([]);
  const [queueListError, setQueueListError] = useState<string | null>(null);
  const [queueError, setQueueError] = useState<string | null>(null);
  const [queueReload, setQueueReload] = useState(0);
  const [briefId, setBriefId] = useState<number | null>(null);
  // A working item's Brief button shows its brief instead of its worker's page.
  const [showBrief, setShowBrief] = useState(false);
  // Every project's queue items; those being worked on (`workers`) are listed in the Agents panel.
  const [allQueue, setAllQueue] = useState<QueueItem[]>([]);
  const workers = useMemo(() => allQueue.filter((i) => ["working", "checks", "review", "talking"].includes(i.state)), [allQueue]);
  // The project higher in the list whose queue must empty before this one's starts, and its item count.
  const [queueAhead, setQueueAhead] = useState<[string, number] | null>(null);
  const [queuePaused, setQueuePaused] = useState(false);
  const [queueLimit, setQueueLimit] = useState<[number, number] | null>(null);
  const [newItemOpen, setNewItemOpen] = useState(wasOpen.newItem);
  useEffect(() => {
    try {
      const open: Open = { dialog, settings: settingsOpen, pair: pairOpen, newItem: newItemOpen, archived: archivedOpen, queue: queueOpen && queueLayout.matches };
      localStorage.setItem(OPEN_KEY, JSON.stringify(open));
    } catch {}
  }, [dialog, settingsOpen, pairOpen, newItemOpen, archivedOpen, queueOpen]);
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
  useEffect(() => void (briefId !== null && setArchivedItem(null)), [briefId]);
  // The brief a queue item link in a terminal opens once its project is selected; otherwise a project or view change closes the brief.
  const briefNext = useRef<number | null>(null);
  // The page the Metrics view returns to when closed.
  const beforeMetrics = useRef<{ project: string | null; view: View | null } | null>(null);
  // Metrics hide the queue, unless a queue item or worker took the main pane meanwhile.
  const metricsShown = !!view?.metrics && briefId === null && archivedItem === null;
  useEffect(() => {
    setArchivedItem(null);
    setBriefId(briefNext.current);
    briefNext.current = null;
  }, [selectedId, view]);
  // Another project's pause must not show, even for a moment, before this project's state loads.
  useEffect(() => (setQueueError(null), setQueuePaused(false)), [contextId]);
  useEffect(() => {
    if (!contextId) return;
    let stopped = false;
    let timer: ReturnType<typeof setTimeout>;
    const load = () =>
      shown()
        .then(() =>
          Promise.all([
            poll<QueueItem[]>("list_queue", { project: contextId }),
            poll<[string, number] | null>("queue_ahead", { project: contextId }),
            poll<QueueItem[]>("list_all_queue"),
            poll<boolean>("queue_paused", { project: contextId }),
            poll<[number, number]>("queue_working_limit", { project: contextId }),
          ]),
        )
        .then(
          ([q, a, w, p, l]) => !stopped && (setQueue(q), setQueueAhead(a), setAllQueue(w), setQueuePaused(p), setQueueLimit(l), setQueueListError(null)),
          (e) => !stopped && e !== UNREACHABLE && setQueueListError(`The queue could not be loaded: ${String(e)}`),
        )
        .then(() => void (!stopped && (timer = setTimeout(load, 2000))));
    load();
    return () => {
      stopped = true;
      clearTimeout(timer);
    };
  }, [contextId, queueReload]);
  const queueHere = queue.filter((i) => i.project_id === contextId);
  const briefItem = queueHere.find((i) => i.id === briefId);
  // A clarify item's conversation, which puts the triager's questions to the user: selecting the item shows it.
  const clarifyTalk = briefItem?.state === "clarify" ? workers.find((w) => w.state === "talking" && w.parent_id === briefItem.id && w.spawn_kind === "clarify") : undefined;
  // The open worker, also when its project's queue is not loaded yet.
  const openWorker = showBrief ? undefined : workers.find((i) => i.id === briefId) ?? clarifyTalk ?? (briefItem && hasWorker(briefItem) ? briefItem : undefined);
  // A Claude Code dialog in the open worker's pane, such as a choice of model, which its transcript never holds.
  const workerPane = openWorker?.worker_pane;
  const [workerAsked, setWorkerAsked] = useState<Asked | null>(null);
  useEffect(() => {
    setWorkerAsked(null);
    if (!workerPane) return;
    let stopped = false;
    const load = () => invoke<Asked | null>("pane_dialog", { pane: workerPane }).then((a) => !stopped && setWorkerAsked(a), () => {});
    load();
    const timer = setInterval(load, 2000);
    return () => {
      stopped = true;
      clearInterval(timer);
    };
  }, [workerPane]);
  const projectWorkers = workers.filter((w) => w.project_id === selectedId);
  const workerRows: Worker[] = workers.filter((w) => w.project_id === contextId).map((w) => ({ ...w, label: (w.state !== "talking" && w.branch) || itemTitle(w) }));
  // Runs a queue command, then loads the queue again; false, with the error shown, if it failed.
  const queueCall: QueueCall = async (cmd, args) => {
    try {
      await invoke(cmd, args);
      setQueueError(null);
      return true;
    } catch (e) {
      setQueueError(String(e));
      return false;
    } finally {
      setQueueReload((n) => n + 1);
    }
  };
  return { queueError, setQueueError, queueListError, briefId, setBriefId, showBrief, setShowBrief, allQueue, setAllQueue, workers, queueAhead, queuePaused, queueLimit, newItemOpen, setNewItemOpen, openNewItem, openNewItemRef, openTalk, deleteItem, setDeleteItem, archiveItem, setArchiveItem, archiveTarget, setArchiveTarget, archivedItem, openArchived, briefNext, beforeMetrics, metricsShown, queueHere, briefItem, clarifyTalk, openWorker, workerAsked, projectWorkers, workerRows, queueCall };
}
