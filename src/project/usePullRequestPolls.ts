import { useEffect, useState } from "react";
import { invoke, shown } from "../transport";
import { cachePrs, prCache, type PullRequest } from "../util";
import { type FolderPr } from "./folderPr";
import { cleanUpMergedPrs, queueFixesForFolder, replaceFolderError } from "./prCleanup";

// How long a folder's polls must fail in a row before the error shows. It counts time, not failures: the back end
// caches each GitHub answer, errors included, for 30 s, so one GitHub failure reaches the sidebar several times.
const PR_ERROR_DELAY_MS = 90_000;

// Asked of the Mac every 5 s per folder; the Mac calls GitHub at most every 30 s per repository and
// shares that answer with the phone, so the list can be up to 30 s old. The cached lists show at
// once; fetches start on every opening and then every 5 s. Each answer cleans up after merges, queues
// fixes and updates the cache.
export function usePullRequestPolls(
  cwds: string[],
  open: boolean,
  onPrs: (cwd: string, prs: PullRequest[]) => void,
  relevantRef: { current: (p: FolderPr) => boolean },
  pre: (cwd: string) => string,
) {
  const [prsErrors, setPrsErrors] = useState<Record<string, string>>({});
  // What Harness's clean-up after a merge seen in the list left undone, until dismissed.
  const [mergeNotes, setMergeNotes] = useState<string[]>([]);
  const [prsFetch, setPrsFetch] = useState(0);
  const [prsInFlight, setPrsInFlight] = useState(0);
  const cwdsKey = cwds.join("\n");
  useEffect(() => {
    if (!open) return;
    const list = cwdsKey ? cwdsKey.split("\n") : [];
    let stopped = false;
    const timers: ReturnType<typeof setTimeout>[] = [];
    // A late answer still updates its own folder's entry; `stopped` keeps it off the new folder's screen.
    const setError = (cwd: string, e: string | null) => !stopped && setPrsErrors((m) => replaceFolderError(m, cwd, e));
    const receive = (cwd: string, r: PullRequest[]) => {
      cleanUpMergedPrs(
        cwd,
        r,
        (old) => relevantRef.current({ ...old, cwd }),
        (note) => !stopped && setMergeNotes((m) => [...m, `${pre(cwd)}${note}`]),
        (e) => setError(cwd, e),
      );
      queueFixesForFolder(cwd, r);
      cachePrs(cwd, r);
      onPrs(cwd, r);
      delete failingSince[cwd];
      setError(cwd, null);
    };
    // When each folder's current run of failed polls began; a success ends the run.
    const failingSince: Record<string, number> = {};
    const fail = (cwd: string, e: unknown) => {
      failingSince[cwd] ??= Date.now();
      // With no earlier list to keep showing, the loading note would hide the failure, so it shows at once.
      if (!prCache.has(cwd) || Date.now() - failingSince[cwd] >= PR_ERROR_DELAY_MS) setError(cwd, String(e));
    };
    setPrsErrors({});
    for (const cwd of list) {
      const load = () => {
        setPrsFetch((n) => n + 1);
        setPrsInFlight((n) => n + 1);
        shown()
          .then(() => invoke<PullRequest[]>("pull_requests", { cwd }))
          .then(
            (r) => receive(cwd, r),
            (e) => fail(cwd, e),
          )
          .then(() => {
            if (stopped) return;
            setPrsInFlight((n) => n - 1);
            timers.push(setTimeout(load, 5000));
          });
      };
      load();
    }
    return () => {
      stopped = true;
      timers.forEach(clearTimeout);
      setPrsInFlight(0);
    };
  }, [cwdsKey, open]);
  const dismissNote = (i: number) => setMergeNotes((m) => m.filter((_, j) => j !== i));
  return { prsErrors, mergeNotes, dismissNote, prsFetch, prsBusy: prsInFlight > 0 };
}
export type PullRequestPolls = ReturnType<typeof usePullRequestPolls>;
