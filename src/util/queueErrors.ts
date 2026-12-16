import { invoke } from "../transport";
import { type Conflict } from "./types";

// An error from outside the queue column, such as a fix the app queues on its own, for the queue's error line
// (useQueueState listens).
export const QUEUE_ERROR_EVENT = "harness-queue-error";
export const reportQueueError = (message: string) => dispatchEvent(new CustomEvent(QUEUE_ERROR_EVENT, { detail: message }));

// What a fix item works on: the pull request `number` (title `title`, branch `branch`) in the checkout at `cwd`, and
// for failed checks the names of the checks that failed.
type FixTarget = { cwd: string; number: number; title: string; branch: string; note: string };

// Adds an item at the front of the queue that fixes `kind` ("checks" or "conflict") on a pull request, with no button
// to show its progress: a failure shows in the queue's error line, and the next poll or merge tries again.
export const queueFix = (kind: "checks" | "conflict", target: FixTarget) =>
  void invoke("add_finishing_item", { ...target, kind }).catch((e) =>
    reportQueueError(`The ${kind === "checks" ? "failed checks" : "conflict"} on #${target.number} could not be queued for fixing: ${e}`),
  );

// An item at the front of the queue for each conflicting pull request, to merge the base branch in and resolve it.
export const queueConflicts = (cwd: string, conflicts: Conflict[] | undefined) => {
  for (const c of conflicts ?? []) queueFix("conflict", { cwd, number: c.number, title: c.title, branch: c.headRefName, note: "" });
};
