import { type Repo } from "./types";

// Each repository's working trees as the open session panel last polled them, so the project's ready count can tell
// which pull requests are on a working tree without polling git a second time.
export let worktreesOf: Record<string, Repo["worktrees"]> = {};
export function setWorktrees(cwd: string, worktrees: Repo["worktrees"]) {
  worktreesOf = { ...worktreesOf, [cwd]: worktrees };
}
