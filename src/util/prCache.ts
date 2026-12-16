import { type PullRequest } from "./types";

// The last pull request list per folder, so a panel shows it at once, also after a restart.
// Stored lists of another shape (an older version of the app) are dropped, as is unreadable data.
// shortcut: a folder that no longer exists keeps its entry (a few hundred bytes); prune if that grows.
export const PR_CACHE_KEY = "pullRequests";
export const prCache = new Map<string, PullRequest[]>(
  (() => {
    try {
      const v = JSON.parse(localStorage.getItem(PR_CACHE_KEY) ?? "{}");
      const ok = (p: any) => typeof p?.number === "number" && typeof p.checks?.state === "string" && Array.isArray(p.checks.failing);
      return Object.entries(v ?? {}).filter((e): e is [string, PullRequest[]] => Array.isArray(e[1]) && e[1].every(ok));
    } catch {
      return [];
    }
  })(),
);

// When each folder's list in `prCache` was stored in this run of the app (Date.now()); none for a list read at start-up.
export const prCacheAt = new Map<string, number>();

// Stores `prs` as `cwd`'s list, now, and saves the cache.
export function cachePrs(cwd: string, prs: PullRequest[]) {
  prCache.set(cwd, prs);
  prCacheAt.set(cwd, Date.now());
  try {
    localStorage.setItem(PR_CACHE_KEY, JSON.stringify(Object.fromEntries(prCache)));
  } catch {}
}

// Sent with `{cwd, number}` when Harness has merged a pull request, so the sidebar's sweep drops it too.
export const PR_MERGED_EVENT = "harness-pr-merged";

// Drops pull request `number`, which Harness has just merged, from `cwd`'s lists, so no project's count waits for the
// next poll or sweep to drop it.
export function forgetMergedPr(cwd: string, number: number) {
  const list = prCache.get(cwd);
  if (list) cachePrs(cwd, list.filter((p) => p.number !== number));
  dispatchEvent(new CustomEvent(PR_MERGED_EVENT, { detail: { cwd, number } }));
}
