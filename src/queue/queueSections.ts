import { hasWorker, type QueueItem } from "../util";

// Whether the item is listed under In progress: it has a worker, or its worker is starting.
export const inWorking = (i: QueueItem) => hasWorker(i) || i.starting;

// Whether the live item is listed under Todo or Overnight: it waits for a worker, and not for its review or the user's answers.
export const inNextOrOvernight = (i: QueueItem) => !i.archived_at && !inWorking(i) && i.state !== "review" && i.state !== "clarify";

// The items of each section. An overnight item that has started, or whose worker is starting, is under In progress.
export function queueSections(items: QueueItem[]) {
  return {
    review: items.filter((i) => i.state === "review"),
    working: items.filter(inWorking),
    next: items.filter((i) => !i.overnight && inNextOrOvernight(i)),
    clarify: items.filter((i) => i.state === "clarify"),
    overnight: items.filter((i) => i.overnight && inNextOrOvernight(i)),
  };
}
