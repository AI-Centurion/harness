import { useSyncExternalStore } from "react";
import { collapsed, type QueueItem, subscribeCollapsed, type Worker } from "../util";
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

// The branch a conversation is working on: its pull request's, else the one its working tree has checked out. No `prs`
// is none loaded yet.
export const findAgentBranch = (w: Worker, prs: FolderPr[] = [], repoList: FolderRepo[]) =>
  w.state === "talking" ? (findAgentPr(w, prs, repoList)?.headRefName ?? findTreeBranch(w.worktree, repoList)?.branch) : undefined;

// A queue worker's recorded pull request, by its folder or its URL. A conversation records none.
const findRecordedPr = (w: QueueItem, prs: FolderPr[]) =>
  w.state === "talking" || !w.pr_number ? undefined : prs.find((p) => p.number === w.pr_number && (p.cwd === w.pr_folder || (!!w.pr_url && p.url === w.pr_url)));

// The pull request an agent works on, among `prs`: a queue worker's recorded one, else the one whose branch its working
// tree has checked out (or, with no tree known, its recorded branch). A conversation records no pull request.
export function findAgentPr(w: QueueItem, prs: FolderPr[], repoList: FolderRepo[]) {
  const recorded = findRecordedPr(w, prs);
  if (recorded) return recorded;
  const tree = findTreeBranch(w.worktree, repoList);
  if (tree) return prs.find((p) => p.cwd === tree.cwd && p.headRefName === tree.branch);
  return w.branch ? prs.find((p) => p.headRefName === w.branch) : undefined;
}

// Whether a queue worker or conversation on pull request `p` is mid-turn: its ready dot waits until the agent stops.
export const hasWorkingAgent = (p: FolderPr, agents: QueueItem[], repoList: FolderRepo[]) =>
  agents.some((w) => w.agent_working && !!findAgentPr(w, [p], repoList));

// Each working agent under the row of its pull request (by `prKey`) when `shown` lists it; `left` holds the rest, in
// order, with every agent that waits or has finished.
export function placeAgents(running: Worker[], shown: FolderPr[], repoList: FolderRepo[]) {
  const under = new Map<string, Worker[]>();
  const left: Worker[] = [];
  for (const w of running) {
    const p = w.agent_working ? findAgentPr(w, shown, repoList) : undefined;
    if (p) under.set(prKey(p), [...(under.get(prKey(p)) ?? []), w]);
    else left.push(w);
  }
  return { under, left };
}

const useShut = (key: string) => useSyncExternalStore(subscribeCollapsed, () => collapsed.includes(key));

// While Agents is collapsed, each working agent goes under its pull request's row when the Pull requests group shows
// that row (`rows`, undefined while not loaded); otherwise every agent is left in the Agents group. `homeward` gives
// the agent with an id when it has stopped working with its pane open and Agents still collapsed: one that leaves its
// pull request's row for that reason flies back to the Agents group.
export function usePlacedAgents(project: string, running: Worker[], rows: FolderPr[] | undefined, repoList: FolderRepo[]) {
  const agentsShut = useShut(`${project}/Agents`);
  const prsShut = useShut(`${project}/Pull requests`);
  const homeward = (id: number) => (agentsShut ? running.find((w) => w.id === id && !w.agent_working) : undefined);
  return { ...placeAgents(running, agentsShut && !prsShut ? (rows ?? []) : [], repoList), homeward };
}
