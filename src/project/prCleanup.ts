import { invoke } from "../transport";
import { type Conflict, prCache, type PullRequest, queueConflicts, queueFix } from "../util";
import { CHECKS_TOLD_KEY, checksTold, CONFLICTS_TOLD_KEY, conflictsTold } from "./told";
import { type FolderPr } from "./folderPr";

// The folders' cached pull request lists, one folder's after another's in folder order; undefined until one is cached.
export function readCachedPrs(cwds: string[]): FolderPr[] | undefined {
  const loaded = cwds.filter((cwd) => prCache.has(cwd));
  // shortcut: one folder's pull requests after another's, in folder order; sort by date if the first five should mix them.
  return loaded.length ? loaded.flatMap((cwd) => prCache.get(cwd)!.map((p) => ({ ...p, cwd }))) : undefined;
}

// `errors` with `cwd`'s error set, or removed when `error` is null.
export function replaceFolderError(errors: Record<string, string>, cwd: string, error: string | null) {
  const next = { ...errors };
  if (error === null) delete next[cwd];
  else next[cwd] = error;
  return next;
}

// A pull request gone from the list may have been merged elsewhere: tidy up after it as the
// Merge button does. The cached list survives a restart, so a merge while the app was closed
// is cleaned up on the folder's first fetch. shortcut: only for pull requests in the last list
// stored for the folder, and only once a panel for it is fetching; a merge from the app's own
// button also comes through here once and finds nothing left. Only pull requests relevant here, as the
// list's filter decides (mine, my agents' whichever account opened them, or ones I review): a colleague's merge is no news to the queue and its branches are not mine to delete.
// One merged into its parent's branch stays in the list as merged: it is cleaned up when it turns merged, not again.
export function cleanUpMergedPrs(
  cwd: string,
  fresh: PullRequest[],
  relevant: (p: PullRequest) => boolean,
  onNote: (note: string) => void,
  onError: (e: string) => void,
) {
  for (const old of prCache.get(cwd) ?? []) {
    if (old.state === "MERGED" || fresh.some((p) => p.number === old.number && p.state !== "MERGED") || !relevant(old)) continue;
    // null: not merged (closed), so no notice.
    invoke<{ note: string; conflicts: Conflict[] } | null>("clean_up_merged", { cwd, number: old.number }).then(
      (left) => {
        if (left === null) return;
        // No panel is open for a merge made elsewhere, so what the clean-up left undone shows in this list.
        if (left.note) onNote(`#${old.number}: ${left.note}`);
        queueConflicts(cwd, left.conflicts);
      },
      (e) => onError(String(e)),
    );
  }
}

const formatToldKey = (cwd: string, n: number) => `${cwd}\n${n}`;

// Drops the told entries of `cwd`'s pull requests that left its list.
function forgetToldPrs(cwd: string, fresh: PullRequest[]) {
  for (const told of [checksTold, conflictsTold])
    for (const key of Object.keys(told)) if (key.startsWith(`${cwd}\n`) && !fresh.some((p) => formatToldKey(cwd, p.number) === key)) delete told[key];
}

// Failed checks or a conflict on a pull request I or a Harness agent opened (an agent may push as a bot): an item at the front of the queue fixes them, unless
// a queue worker already has the pull request (queue.rs `add_finishing`). One item per head commit.
function queueFixesForPr(cwd: string, p: PullRequest) {
  if (!(p.mine || p.agentProject) || !p.headRefOid || p.state === "MERGED") return;
  const told = formatToldKey(cwd, p.number);
  // A conflict with the base branch, however it came (a push to it outside the app, a merge on GitHub), gets
  // the same item a merge's clean-up adds.
  if (p.mergeable === "CONFLICTING" && conflictsTold[told] !== p.headRefOid) {
    conflictsTold[told] = p.headRefOid;
    queueFix("conflict", { cwd, number: p.number, title: p.title, branch: p.headRefName, note: "" });
  }
  if (p.checks.state !== "failed" || checksTold[told] === p.headRefOid) return;
  checksTold[told] = p.headRefOid;
  queueFix("checks", { cwd, number: p.number, title: p.title, branch: p.headRefName, note: p.checks.failing.join(", ") });
}

// shortcut: only while a panel for the folder is fetching, like the merge clean-up.
export function queueFixesForFolder(cwd: string, fresh: PullRequest[]) {
  forgetToldPrs(cwd, fresh);
  fresh.forEach((p) => queueFixesForPr(cwd, p));
  try {
    localStorage.setItem(CHECKS_TOLD_KEY, JSON.stringify(checksTold));
    localStorage.setItem(CONFLICTS_TOLD_KEY, JSON.stringify(conflictsTold));
  } catch {}
}
