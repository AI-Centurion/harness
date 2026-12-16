import { hasWorker, type QueueItem } from "../util";

// Whether the item is listed under Working: it has a worker, or its worker is starting.
export const inWorking = (i: QueueItem) => hasWorker(i) || i.starting;

// The items of each section. An overnight item that has started, or whose worker is starting, is under Working.
export function queueSections(items: QueueItem[]) {
  const waiting = (i: QueueItem) => !inWorking(i) && i.state !== "review" && i.state !== "clarify";
  return {
    review: items.filter((i) => i.state === "review"),
    working: items.filter(inWorking),
    next: items.filter((i) => !i.overnight && waiting(i)),
    clarify: items.filter((i) => i.state === "clarify"),
    overnight: items.filter((i) => i.overnight && waiting(i)),
  };
}
