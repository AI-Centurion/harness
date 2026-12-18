import { type Worker } from "../util";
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

// The pull request an agent works on, among `prs`: a queue worker's recorded one, else the one whose branch its working
// tree has checked out (or, with no tree known, its recorded branch). A conversation records no pull request.
export function findAgentPr(w: Worker, prs: FolderPr[], repoList: FolderRepo[]) {
  const recorded = w.state !== "talking" && w.pr_number ? prs.find((p) => p.number === w.pr_number && (p.cwd === w.pr_folder || (!!w.pr_url && p.url === w.pr_url))) : undefined;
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
