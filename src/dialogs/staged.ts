import { baseName } from "../util";

export type ContextTab = "repo" | "folder";
// A context the Add project context dialog adds: a repository to clone, or a folder's path. `dependabot`, when set,
// is whether the project shows Dependabot's pull requests for it.
export type ContextToAdd = { kind: ContextTab; value: string; dependabot?: boolean };
// Runs while the dialog's list is added, after each item with its index and its error, or null once it is in.
export type ContextProgress = (index: number, error: string | null) => void;
// An item on the dialog's list: while adding, `state` says whether it is being added or is in; after, a failed one
// keeps its error.
export type Staged = ContextToAdd & { state?: "adding" | "added"; error?: string };

export const TABS: [ContextTab, string][] = [
  ["repo", "Repo"],
  ["folder", "Folder"],
];

export const stagedName = (s: ContextToAdd) => (s.kind === "repo" ? s.value : baseName(s.value));

export function stagedStatus(s: Staged) {
  if (s.state === "added") return "Added";
  if (s.state === "adding") return s.kind === "repo" ? "Cloning…" : "Adding…";
  return s.kind === "repo" ? "Repo" : "Folder";
}

// Marks item `index` in or failed, and the next one as being added.
export function markProgress(list: Staged[], index: number, error: string | null): Staged[] {
  return list.map((s, i) => {
    if (i === index) return error ? { ...s, state: undefined, error } : { ...s, state: "added" };
    return i === index + 1 ? { ...s, state: "adding" } : s;
  });
}
