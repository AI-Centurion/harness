import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { invoke, shown, UNREACHABLE } from "../transport";
import { type FolderPrs, findWaiting } from "../waiting";
import { prCache, prCacheAt, type Project, type QueueItem, type Row, unreadKey, type View, worktreesOf } from "../util";
import { itemRank } from "../queue";
import { makePrHere } from "../prHere";
import { chimeKey, useChimes } from "./useChimes";
import type { Swept } from "./usePrSweep";
import { isFollowing } from "../follow/session";

const itemPrefix = unreadKey.item(0).slice(0, 2);
// The seen rank of a key whose rank fell before the user opened it: blue whatever its rank, until it is opened.
export const UNOPENED = -1;

export function useWaiting({ projects, projectRows, selectedId, swept, allQueue, workers, active, briefId, view }: {
  projects: Project[];
  projectRows: (p: Project) => Row[];
  selectedId: string | null;
  swept: Swept;
  allQueue: QueueItem[];
  workers: QueueItem[];
  active: Project[];
  briefId: number | null;
  view: View | null;
}) {
  // A folder's pull requests: the open project's page's own list first, so the sidebar counts what the project shows;
  // for another project, the newer of the sweep's and the page's last list, so a list a merge changed is not replaced
  // by an older sweep answer. Less the pull requests another project's queue items are on (`makePrHere`).
  const pageListFirst = (p: Project, c: string) => p.id === selectedId || (prCacheAt.get(c) ?? 0) > (swept[c]?.at ?? 0);
  const newestList = (p: Project, c: string) => (pageListFirst(p, c) ? prCache.get(c) : undefined) ?? swept[c]?.prs ?? prCache.get(c) ?? [];
  const prHere = makePrHere(projects, allQueue, (c) => swept[c]?.github ?? undefined);
  const folderPrs = (p: Project, c: string): FolderPrs => ({
    list: newestList(p, c).filter((pr) => prHere(p.id, c, pr)),
    trees: worktreesOf[c] ?? swept[c]?.worktrees ?? [],
  });
  const waitingTargets = (p: Project) => findWaiting(p, projectRows(p), allQueue, workers, (c) => folderPrs(p, c));
  const targets = active.map((p) => [p, waitingTargets(p)] as const);
  useChimes(
    targets.flatMap(([p, t]) => [...t.questions, ...t.prs].map((q) => chimeKey(p.id, q))),
    targets.filter(([, t]) => t.blocked).map(([p]) => p.id),
  );
  const waiting = (p: Project) => {
    const t = waitingTargets(p);
    return { questions: t.questions.length, clarifyItems: t.clarifyItems, prs: t.prs.length, blocked: t.blocked };
  };
  // How far each thing that can turn blue has come (`unreadKey` → rank), by project: a session or queue
  // worker is 1 once it stops working (it has replied), a queue item `itemRank` (1 while in Clarify).
  const ranks = (p: Project): [string, number][] => [
    ...projectRows(p).flatMap((r) =>
      r.session
        ? [[unreadKey.session(r.key), r.session.working ? 0 : 1] as [string, number]]
        : [],
    ),
    ...allQueue.filter((i) => i.project_id === p.id).map((i): [string, number] => [unreadKey.item(i.id), itemRank(i)]),
    ...workers.filter((i) => i.project_id === p.id && i.worker_pane).map((i): [string, number] => [unreadKey.worker(i.id), i.agent_working ? 0 : 1]),
  ];
  const allRanks = active.flatMap(ranks);
  // The rank the user last saw of each key, stored so what changed while the app was closed is still blue. A session or
  // worker key seen for the first time is taken as seen; a queue item's key seen for the first time with a rank above 0
  // (one that arrives already in Clarify) is saved as 0, so it is unread, unless it is open. A rank that falls (an item
  // leaving Clarify, an agent working again) is saved too, so its next rise shows; but one that falls while unread is
  // saved as UNOPENED, so it stays blue until it is opened.
  // shortcut: keys of things gone from the lists stay stored; prune them if the stored list grows large.
  // Kept in the database's settings table, so the Mac's window and the phone agree; null until the first load answers,
  // so nothing is taken as seen for the first time before the stored ranks are known.
  const [seen, setSeen] = useState<Record<string, number> | null>(null);
  const [seenError, setSeenError] = useState<string | null>(null);
  // Bumped by each save, so a load that started before it cannot put back the ranks from before it.
  const seenSaves = useRef(0);
  // Each key's rank when the seen ranks were last brought up to date, so a fall can be told from a rank that was low.
  const lastRanks = useRef<Record<string, number>>({});
  // Read again every 5 s, so what another device opened stops being blue here too.
  useEffect(() => {
    let stopped = false;
    let timer: ReturnType<typeof setTimeout>;
    const load = () => {
      const n = seenSaves.current;
      shown()
        .then(() => invoke<Record<string, number> | null>("get_seen"))
        .then(
          (s) => {
            if (stopped || n !== seenSaves.current) return;
            const next = s ?? {};
            setSeen((old) => (old && JSON.stringify(old) === JSON.stringify(next) ? old : next));
            setSeenError((e) => (e?.startsWith("Could not load") ? null : e));
          },
          (e) => !stopped && e !== UNREACHABLE && setSeenError(`Could not load which items were already read: ${e}`),
        )
        .then(() => void (!stopped && (timer = setTimeout(load, 5000))));
    };
    load();
    return () => {
      stopped = true;
      clearTimeout(timer);
    };
  }, []);
  // What is open now is seen as it changes: the selected session and the open queue item. Opening an item's pull
  // request does not: the two change apart, so the item's dot goes only when the item is opened.
  const opened = new Set<string>();
  if (briefId !== null) opened.add(unreadKey.item(briefId)).add(unreadKey.worker(briefId));
  if (selectedId && view && view.pr === undefined && view.file === undefined && view.artifact === undefined) opened.add(unreadKey.session(view.session));
  const ranksKey = JSON.stringify([allRanks, [...opened]]);
  // The seen rank to save for key `k` at rank `r`, stored as `was`; undefined to keep `was`.
  const nextSeen = (k: string, r: number, was: number | undefined) => {
    if (was === undefined) return k.startsWith(itemPrefix) && r > 0 && !opened.has(k) ? 0 : r;
    if (opened.has(k)) return r === was ? undefined : r;
    if (was === UNOPENED) return undefined;
    const before = lastRanks.current[k] ?? r;
    if (r < before && was < before) return UNOPENED;
    return r < was ? r : undefined;
  };
  // A layout effect, so a rank that fell while unread is marked before the row is painted without its dot.
  useLayoutEffect(() => {
    // What a presenter opens here is not read by this person.
    if (!seen || isFollowing()) return;
    const changed: Record<string, number> = {};
    for (const [k, r] of allRanks) {
      const next = nextSeen(k, r, seen[k]);
      if (next !== undefined) changed[k] = next;
    }
    lastRanks.current = Object.fromEntries(allRanks);
    if (!Object.keys(changed).length) return;
    seenSaves.current++;
    // Only the changed keys are sent; the back end merges them into the stored ranks.
    invoke("save_seen", { changed }).then(
      () => setSeenError(null),
      (e) => setSeenError(`Could not save which items were already read: ${e}`),
    );
    setSeen({ ...seen, ...changed });
  }, [ranksKey, seen]);
  const isUnread = (k: string, r: number) => seen?.[k] !== undefined && (seen[k] === UNOPENED || (r > 0 && r > seen[k]));
  const unread = (p: Project) => new Set(ranks(p).flatMap(([k, r]) => (isUnread(k, r) ? [k] : [])));
  return { waitingTargets, waiting, unread, seenError, prHere };
}
