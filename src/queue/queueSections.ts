import { hasWorker, type QueueItem } from "../util";

// Whether the item is listed under In progress: it has a worker, or its worker is starting.
export const inWorking = (i: QueueItem) => hasWorker(i) || i.starting;

// Whether the live item is listed under Todo or Overnight: it waits for a worker, and not for its review or the user's answers.
export const inNextOrOvernight = (i: QueueItem) => !i.archived_at && !inWorking(i) && i.state !== "review" && i.state !== "clarify";

// Whether a waiting item goes under Overnight: a ticket nested under one that waits too goes where its lead goes.
function overnight(i: QueueItem, items: QueueItem[]) {
  const lead = i.lead_id === null ? undefined : items.find((l) => l.id === i.lead_id);
  return lead && inNextOrOvernight(lead) ? lead.overnight : i.overnight;
}

// Whether `i` is nested under a ticket of the same `section`, so it is listed under that ticket rather than in its own place.
export const nestedIn = (i: QueueItem, section: QueueItem[]) => i.lead_id !== null && section.some((l) => l.id === i.lead_id);

// The `section` in its order, each bundle in its lead's place: the tickets nested under a lead follow it.
export function bundled(section: QueueItem[]) {
  return section.filter((i) => !nestedIn(i, section)).flatMap((i) => [i, ...section.filter((n) => n.lead_id === i.id)]);
}

// The items of each section. An overnight item that has started, or whose worker is starting, is under In progress.
export function queueSections(items: QueueItem[]) {
  const waiting = items.filter(inNextOrOvernight);
  return {
    review: items.filter((i) => i.state === "review"),
    working: bundled(items.filter(inWorking)),
    next: bundled(waiting.filter((i) => !overnight(i, items))),
    clarify: items.filter((i) => i.state === "clarify"),
    overnight: bundled(waiting.filter((i) => overnight(i, items))),
  };
}
