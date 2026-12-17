import { type QueueItem } from "./queueTypes";

// What a row and the brief's heading call an item: the triager's description, else the start of the user's text.
// An item whose worker runs: working, or kept while its pull request's checks run.
export const hasWorker = (i: QueueItem) => i.state === "working" || i.state === "checks";

// What a running worker or conversation is doing, in a few words: compacting its conversation, else its newest step.
export const COMPACTING = "Compacting…";
export const agentStep = (i: QueueItem) => (i.agent_compacting ? COMPACTING : i.step);

export const itemTitle = (i: QueueItem) => i.description || i.text.split("\n")[0] || "Images only";
