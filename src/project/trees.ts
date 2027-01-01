import { baseName, type QueueItem, type Repo } from "../util";

// A working tree row's view-transition-name, the same in its group and under its agent.
export const moveName = (path: string) => `tree-${path.replace(/[^\w-]/g, "_")}`;
// Whether a working tree is a slot of a pool: `wt-<n>`, or `wtc-<n>` and `agent-<n>` as in the old pools, each
// followed by `-<agent name>` while an agent holds it (git.rs `is_slot`).
export const isSlot = (path: string) => /^(wtc?-\d+(-.+)?|agent-\d+(-.+)?)$/.test(baseName(path));
// Whether a working tree is the copy of `main` triagers read (git.rs `triage_copy`), which Harness keeps for itself.
export const isTriageCopy = (path: string) => /\/harness-harness(-dev)?\/triage\//.test(path);

// A slot of the pool as its folder's name and the branch of `holder`, the queue item that holds it (its recorded
// branch, also while the slot is detached), or for a conversation the branch checked out there; any other working
// tree by its folder's name.
export const treeLabel = (w: Repo["worktrees"][number], holder?: QueueItem) =>
  isSlot(w.path) ? `${baseName(w.path)} ${(holder?.state !== "talking" && holder?.branch) || w.branch || "detached"}` : baseName(w.path);
