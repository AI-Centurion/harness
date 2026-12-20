import { type Worker } from "../util";
import { findAgentPr } from "./agentPrs";
import { type FolderPr, prKey } from "./folderPr";
import { type FolderRepo } from "./types";

// Where each running agent goes in WORK: under the row of its pull request (by `prKey`) when `shown` lists it, working
// or not, a conversation too (by the branch of its working tree); else a worker among those with no pull request, and
// a conversation last.
export function placeWork(running: Worker[], shown: FolderPr[], repoList: FolderRepo[]) {
  const under = new Map<string, Worker[]>();
  const loose: Worker[] = [];
  const talks: Worker[] = [];
  for (const w of running) {
    const p = findAgentPr(w, shown, repoList);
    if (p) under.set(prKey(p), [...(under.get(prKey(p)) ?? []), w]);
    else if (w.state === "talking") talks.push(w);
    else loose.push(w);
  }
  return { under, loose, talks };
}
