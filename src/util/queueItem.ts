import { type QueueItem } from "./queueTypes";

// What a row and the brief's heading call an item: the triager's description, else the start of the user's text.
// An item whose worker runs: working, or kept while its pull request's checks run.
export const hasWorker = (i: QueueItem) => i.state === "working" || i.state === "checks";

export const itemTitle = (i: QueueItem) => i.description || i.text.split("\n")[0] || "Images only";
