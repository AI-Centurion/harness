import { type Dispatch, type SetStateAction, useEffect, useRef } from "react";
import { invoke, shown } from "../transport";
import type { Project, PullRequest, Repo, Row } from "../util";

// Each folder's open pull requests and working trees, as the sweep last found them.
export type Swept = Record<string, { prs: PullRequest[]; worktrees: Repo["worktrees"] }>;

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
        // A folder that is not a GitHub repository, or a failed call, counts as none.
        const found = await shown()
          .then(() => Promise.all([invoke<PullRequest[]>("swept_pull_requests", { cwd }), invoke<Repo>("git_repo", { cwd })]))
          .catch(() => null);
        setSwept(({ [cwd]: _, ...s }) => (found ? { ...s, [cwd]: { prs: found[0], worktrees: found[1].worktrees } } : s));
      }
      if (!stopped) timer = setTimeout(sweep, 5 * 60_000);
    };
    sweep();
    return () => {
      stopped = true;
      clearTimeout(timer);
    };
  }, [projectsLoaded]);
  return { projectsLoaded };
}
