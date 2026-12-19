import { type Worker } from "../util";
import { findAgentPr } from "./agentPrs";
import { type FolderPr, prKey } from "./folderPr";
import { listShownTrees } from "./treeRows";
import { type FolderRepo } from "./types";

// Where each running agent goes in WORK: a worker under the row of its pull request (by `prKey`) when `shown` lists it,
// working or not; else among the workers with no pull request. Conversations go last.
export function placeWork(running: Worker[], shown: FolderPr[], repoList: FolderRepo[]) {
  const under = new Map<string, Worker[]>();
  const loose: Worker[] = [];
  const talks: Worker[] = [];
  for (const w of running) {
    if (w.state === "talking") {
      talks.push(w);
      continue;
    }
    const p = findAgentPr(w, shown, repoList);
    if (p) under.set(prKey(p), [...(under.get(prKey(p)) ?? []), w]);
    else loose.push(w);
  }
  return { under, loose, talks };
}

// The listed working trees no running agent holds, which WORK shows on their own rows.
export const listLooseTrees = (repoList: FolderRepo[], workers: Worker[], running: Worker[]) =>
  repoList.flatMap((r) => listShownTrees(r, workers).filter((t) => !running.some((w) => w.worktree === t.path)));
