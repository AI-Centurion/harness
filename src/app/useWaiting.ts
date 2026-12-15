import { useEffect, useRef, useState } from "react";
import { invoke, shown, UNREACHABLE } from "../transport";
import { type FolderPrs, findWaiting } from "../waiting";
import { prCache, prCacheAt, type Project, type QueueItem, type Row, unreadKey, type View, worktreesOf } from "../util";
import { itemRank } from "../queue";
import { chimeKey, useChimes } from "./useChimes";
import type { Swept } from "./usePrSweep";

const itemPrefix = unreadKey.item(0).slice(0, 2);

export function useWaiting({ projectRows, selectedId, swept, allQueue, workers, active, briefId, view }: {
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
  // by an older sweep answer.
  const pageListFirst = (p: Project, c: string) => p.id === selectedId || (prCacheAt.get(c) ?? 0) > (swept[c]?.at ?? 0);
  const folderPrs = (p: Project, c: string): FolderPrs => ({
    list: (pageListFirst(p, c) ? prCache.get(c) : undefined) ?? swept[c]?.prs ?? prCache.get(c) ?? [],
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
    return { questions: t.questions.length, prs: t.prs.length, blocked: t.blocked };
  };
  // How far each thing that can turn blue has come (`unreadKey` → rank), by project: a session or queue
  // worker is 1 once it stops working (it has replied), a queue item `itemRank` (1 while proposed or in Clarify).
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
  // (one that arrives already proposed) is saved as 0, so it is unread, unless it is open. A rank that falls (an item
  // leaving Clarify, an agent working again) is saved too, so its next rise shows.
  // shortcut: keys of things gone from the lists stay stored; prune them if the stored list grows large.
  // Kept in the database's settings table, so the Mac's window and the phone agree; null until the first load answers,
  // so nothing is taken as seen for the first time before the stored ranks are known.
  const [seen, setSeen] = useState<Record<string, number> | null>(null);
  const [seenError, setSeenError] = useState<string | null>(null);
  // Bumped by each save, so a load that started before it cannot put back the ranks from before it.
  const seenSaves = useRef(0);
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
  useEffect(() => {
    if (!seen) return;
    const changed: Record<string, number> = {};
    for (const [k, r] of allRanks) {
      if (seen[k] === undefined) changed[k] = k.startsWith(itemPrefix) && r > 0 && !opened.has(k) ? 0 : r;
      else if (r < seen[k] || (opened.has(k) && r !== seen[k])) changed[k] = r;
    }
    if (!Object.keys(changed).length) return;
    seenSaves.current++;
    // Only the changed keys are sent; the back end merges them into the stored ranks.
    invoke("save_seen", { changed }).then(
      () => setSeenError(null),
      (e) => setSeenError(`Could not save which items were already read: ${e}`),
    );
    setSeen({ ...seen, ...changed });
  }, [ranksKey, seen]);
  const unread = (p: Project) => new Set(ranks(p).flatMap(([k, r]) => (r > 0 && seen?.[k] !== undefined && r > seen[k] ? [k] : [])));
  return { waitingTargets, waiting, unread, seenError };
}
