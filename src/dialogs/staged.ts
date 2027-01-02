import { DRIVE_KIND_NAMES, type DriveItem, type DriveKind } from "../google/types";
import { baseName } from "../util";

export type ContextTab = "repo" | "folder" | "drive";
// A context the Add project context dialog adds: a repository to clone, a folder's path, or the id of a file or folder in
// Google Drive, with its name and kind there. `dependabot`, when set, is whether the project shows Dependabot's pull
// requests for it.
export type ContextToAdd = { kind: ContextTab; value: string; dependabot?: boolean; driveItem?: { name: string; kind: DriveKind } };
// Runs while the dialog's list is added, after each item with its index and its error, or null once it is in.
export type ContextProgress = (index: number, error: string | null) => void;
// An item on the dialog's list: while adding, `state` says whether it is being added or is in; after, a failed one
// keeps its error.
export type Staged = ContextToAdd & { state?: "adding" | "added"; error?: string };

export const TABS: [ContextTab, string][] = [
  ["repo", "Repo"],
  ["folder", "Folder"],
  ["drive", "Google Drive"],
];

export const driveContext = ({ id, name, kind }: DriveItem): ContextToAdd => ({ kind: "drive", value: id, driveItem: { name, kind } });

export const stagedName = (s: ContextToAdd) => s.driveItem?.name ?? (s.kind === "repo" ? s.value : baseName(s.value));

const ADDING: Record<ContextTab, string> = { repo: "Cloning…", folder: "Adding…", drive: "Copying…" };

export function stagedStatus(s: Staged) {
  if (s.state === "added") return "Added";
  if (s.state === "adding") return ADDING[s.kind];
  if (s.driveItem) return DRIVE_KIND_NAMES[s.driveItem.kind];
  return s.kind === "repo" ? "Repo" : "Folder";
}

// Marks item `index` in or failed, and the next one as being added.
export function markProgress(list: Staged[], index: number, error: string | null): Staged[] {
  return list.map((s, i) => {
    if (i === index) return error ? { ...s, state: undefined, error } : { ...s, state: "added" };
    return i === index + 1 ? { ...s, state: "adding" } : s;
  });
}
