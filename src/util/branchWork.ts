import { type QueueItem } from "./queueTypes";
import { agentStep, itemTitle } from "./queueItem";

// The live deklonk item the pull request on `branch` waits for before it may merge: the one its ticket spawned
// (queue.rs `list_all`), or one that cleans it (queue.rs `busy_branches`).
export const deklonkOn = (workers: QueueItem[], branch: string) =>
  workers.find((i) => i.branch === branch && i.deklonk)?.deklonk ??
  workers.find((i) => i.kind === "deklonk" && i.merged_prs.some((p) => p.branch === branch))?.id ??
  null;

// One row for each queue worker working on a pull request's branch: who (`item` is its item id) and `text`, what it is doing.
// "checks" too: once its pull request opens, the worker is kept on it while the checks run, as the Agents list shows.
type Work = { name: string; text: string; item: number; working: boolean; number?: number; agentName?: string | null };
export const workOn = (workers: QueueItem[], branch: string): Work[] =>
  workers
    .filter((i) => ["working", "checks"].includes(i.state) && i.branch === branch && i.worker_pane)
    .map((i) => ({ name: itemTitle(i), text: agentStep(i) ?? "", item: i.id, working: !!i.agent_working, number: i.agent_number ?? undefined, agentName: i.agent_name }));
