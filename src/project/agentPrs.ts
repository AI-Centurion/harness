import { useSyncExternalStore } from "react";
import { collapsed, subscribeCollapsed, type Worker } from "../util";
import { type FolderPr, prKey } from "./folderPr";
import { type FolderRepo } from "./types";

// The branch checked out in an agent's working tree, with the folder of the repository it belongs to.
function findTreeBranch(path: string | null, repoList: FolderRepo[]) {
  for (const r of repoList) {
    const tree = r.worktrees.find((t) => t.path === path);
    if (tree?.branch) return { cwd: r.cwd, branch: tree.branch };
  }
  return undefined;
}

// A queue worker's recorded pull request, by its folder or its URL. A conversation records none.
const findRecordedPr = (w: Worker, prs: FolderPr[]) =>
  w.state === "talking" || !w.pr_number ? undefined : prs.find((p) => p.number === w.pr_number && (p.cwd === w.pr_folder || (!!w.pr_url && p.url === w.pr_url)));

// The pull request an agent works on, among `prs`: a queue worker's recorded one, else the one whose branch its working
// tree has checked out (or, with no tree known, its recorded branch). A conversation records no pull request.
export function findAgentPr(w: Worker, prs: FolderPr[], repoList: FolderRepo[]) {
  const recorded = findRecordedPr(w, prs);
  if (recorded) return recorded;
  const tree = findTreeBranch(w.worktree, repoList);
  if (tree) return prs.find((p) => p.cwd === tree.cwd && p.headRefName === tree.branch);
  return w.branch ? prs.find((p) => p.headRefName === w.branch) : undefined;
}

// Each agent under the row of its pull request (by `prKey`) when `shown` lists it; `left` holds the rest, in order.
export function placeAgents(running: Worker[], shown: FolderPr[], repoList: FolderRepo[]) {
  const under = new Map<string, Worker[]>();
  const left: Worker[] = [];
  for (const w of running) {
    const p = findAgentPr(w, shown, repoList);
    if (p) under.set(prKey(p), [...(under.get(prKey(p)) ?? []), w]);
    else left.push(w);
  }
  return { under, left };
}

const useShut = (key: string) => useSyncExternalStore(subscribeCollapsed, () => collapsed.includes(key));

// While Agents is collapsed, each agent goes under its pull request's row when the Pull requests group shows that row
// (`rows`, undefined while not loaded); otherwise every agent is left in the Agents group.
export function usePlacedAgents(project: string, running: Worker[], rows: FolderPr[] | undefined, repoList: FolderRepo[]) {
  const agentsShut = useShut(`${project}/Agents`);
  const prsShut = useShut(`${project}/Pull requests`);
  return placeAgents(running, agentsShut && !prsShut ? (rows ?? []) : [], repoList);
}
