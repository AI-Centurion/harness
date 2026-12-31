import { type QueueItem } from "../util";

export const SIZES = ["paper cut", "small", "large", "x-large"];

// Whether a queue item shows its blue dot: 1 while it is in Clarify, 0 in every other state. An item turns
// blue when it moves to Clarify; leaving it drops the rank to 0, which is saved as seen,
// so a later return to Clarify turns it blue again.
export const itemRank = (i: QueueItem) => (i.state === "clarify" ? 1 : 0);

export const CATEGORY_LABEL = { bug: "Bug", feature: "Feature", chore: "Chore" };

export const QUEUE_LABEL: Record<QueueItem["state"], string> = {
  triaging: "Triaging",
  queued: "Queued",
  hold: "Changing",
  failed: "Triage failed",
  working: "In progress",
  checks: "Checks running",
  review: "Waiting to merge",
  work_failed: "Work failed",
  stopped: "Stopped",
  talking: "Chat",
  clarify: "Questions for you",
};

// The state's label for an item: a review item with no pull request waits for the user's review, not to be merged.
export const queueLabel = (item: QueueItem) => (item.state === "review" && !item.pr_number && !item.pr_url ? "Waiting for review" : QUEUE_LABEL[item.state]);

export const TALK_HINT = "A conversation with its own Claude, outside the queue, that answers your questions and, when you ask, edits files, runs commands, commits and opens pull requests. It is listed under Agents until you end it.";
