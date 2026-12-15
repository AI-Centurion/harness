import { type Dispatch, type SetStateAction, useEffect, useRef } from "react";
import { invoke, shown } from "../transport";
import { type Project, type PullRequest, PR_MERGED_EVENT, type Repo, type Row } from "../util";

// Each folder's open pull requests and working trees, as the sweep last found them, and when `prs` was asked for
// (Date.now()): the open project's polls and Harness's own merges update it too.
export type Swept = Record<string, { prs: PullRequest[]; worktrees: Repo["worktrees"]; at: number }>;

// `swept` with `cwd`'s entry the answer to a sweep asked at `at`, or without it when the sweep found nothing. A list
// newer than the answer (a poll's, or one a merge changed while the sweep ran) stays.
export function storeSweep(swept: Swept, cwd: string, at: number, found: [PullRequest[], Repo] | null): Swept {
  const { [cwd]: old, ...rest } = swept;
  if (!found) return rest;
  const prs = old && old.at > at ? { prs: old.prs, at: old.at } : { prs: found[0], at };
  return { ...rest, [cwd]: { ...prs, worktrees: found[1].worktrees } };
}

// `swept` without pull request `number` in `cwd`, which Harness has merged.
export function dropMerged(swept: Swept, cwd: string, number: number): Swept {
  const old = swept[cwd];
  return old ? { ...swept, [cwd]: { ...old, prs: old.prs.filter((p) => p.number !== number), at: Date.now() } } : swept;
}

export function usePrSweep({ projects, active, projectRows, setSwept }: {
  projects: Project[];
  active: Project[];
  projectRows: (p: Project) => Row[];
  setSwept: Dispatch<SetStateAction<Swept>>;
}) {
  // Every sidebar project's folders, checked one after another every 5 minutes, from when the
  // projects have loaded, for open pull requests (a Dependabot one, and those ready to merge); kept in memory.
  // The open project reads its session panel's own list instead, which it refreshes every 5 s.
  const sweepCwds = useRef<string[]>([]);
  sweepCwds.current = [...new Set(active.flatMap((p) => projectRows(p).flatMap((r) => r.cwds)))];
  const projectsLoaded = projects.length > 0;
  useEffect(() => {
    if (!projectsLoaded) return;
    let stopped = false;
    let timer: ReturnType<typeof setTimeout>;
    const sweep = async () => {
      for (const cwd of sweepCwds.current) {
        if (stopped) return;
        let at = Date.now();
        // A folder that is not a GitHub repository, or a failed call, counts as none.
        const found = await shown()
          .then(() => {
            at = Date.now();
            return Promise.all([invoke<PullRequest[]>("swept_pull_requests", { cwd }), invoke<Repo>("git_repo", { cwd })]);
          })
          .catch(() => null);
        setSwept((s) => storeSweep(s, cwd, at, found));
      }
      if (!stopped) timer = setTimeout(sweep, 5 * 60_000);
    };
    sweep();
    return () => {
      stopped = true;
      clearTimeout(timer);
    };
  }, [projectsLoaded]);
  useEffect(() => {
    const merged = (e: Event) => {
      const { cwd, number } = (e as CustomEvent<{ cwd: string; number: number }>).detail;
      setSwept((s) => dropMerged(s, cwd, number));
    };
    addEventListener(PR_MERGED_EVENT, merged);
    return () => removeEventListener(PR_MERGED_EVENT, merged);
  }, []);
  return { projectsLoaded };
}
