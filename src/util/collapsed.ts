import { invoke } from "../transport";
import { flushSync } from "react-dom";

// Panel groups whose contents are hidden, as `<project id>/<group name>`, shared by every session panel of
// the project. `<project id>/` marks a project whose groups were set up (see seedCollapsed), and "/" that
// the plain names an older version kept for every project were copied to each project. AGENT_WORK_LINE_ENTRY
// hides the projects below the agent work line.
// Kept only in the database's settings table, so the Mac's window and the phone show the same groups shut.
export const AGENT_WORK_LINE_ENTRY = "/Agent work line";
export let collapsed: string[] = [];
const collapsedListeners = new Set<() => void>();
// The last failed load or save, shown above the project list until the next save works.
export let collapsedError: string | null = null;
function setCollapsedError(e: string | null) {
  collapsedError = e;
  collapsedListeners.forEach((l) => l());
}
function setCollapsed(next: string[]) {
  collapsed = next;
  collapsedListeners.forEach((l) => l());
}
function saveCollapsed() {
  invoke("save_collapsed_groups", { groups: collapsed }).then(
    () => collapsedError && setCollapsedError(null),
    (e) => setCollapsedError(`Could not save which groups are collapsed: ${e}`),
  );
}
const collapsedReady = invoke<string[] | null>("get_collapsed_groups").then(
  (saved) => {
    // Older versions named the Agents group "Sub-agents" and Project context "Contexts"; the next save stores the new names.
    if (saved) setCollapsed(saved.map((n) => n.replace(/(^|\/)Sub-agents$/, "$1Agents").replace(/(^|\/)Contexts$/, "$1Project context")));
    return true;
  },
  (e) => {
    setCollapsedError(`Could not load which groups are collapsed: ${e}`);
    return false;
  },
);
// Waits for the database's list, so a click before it answers cannot save a list missing the saved entries.
// When the list did not load (a guest is refused it), only the agent work line still toggles, without saving.
export async function toggleCollapsed(name: string) {
  const loaded = await collapsedReady;
  if (!loaded && name !== AGENT_WORK_LINE_ENTRY) return;
  const change = () => setCollapsed(collapsed.includes(name) ? collapsed.filter((n) => n !== name) : [...collapsed, name]);
  // Working tree rows move between their group and their agents, and agent rows between theirs and their pull
  // requests; the shared view-transition-name animates the move.
  if ((name.endsWith("/Working trees") || name.endsWith("/Agents")) && document.startViewTransition) document.startViewTransition(() => flushSync(change));
  else change();
  if (loaded) saveCollapsed();
}
// A new project shows its Pull requests, Agents and Project context; its other groups start collapsed.
const NEW_PROJECT_SHUT = ["Important files", "Artifacts", "Branches", "Working trees"];
// Sets up the groups of projects not seen before: the first time, every project keeps the names an older version
// shared between projects; after that, a project is new and gets NEW_PROJECT_SHUT.
// shortcut: a deleted project's entries stay (a few dozen bytes each); prune them if that grows.
export async function seedCollapsed(ids: string[]) {
  if (!(await collapsedReady)) return;
  const migrated = collapsed.includes("/");
  const fresh = ids.filter((id) => !collapsed.includes(`${id}/`));
  if (migrated && !fresh.length) return;
  const names = migrated
    ? NEW_PROJECT_SHUT
    : collapsed.filter((n) => !n.includes("/")).map((n) => (n === "Folders" ? "Project context" : n));
  setCollapsed([
    ...collapsed.filter((n) => n.includes("/")),
    ...(migrated ? [] : ["/"]),
    ...fresh.flatMap((id) => [`${id}/`, ...names.map((n) => `${id}/${n}`)]),
  ]);
  saveCollapsed();
}
export function subscribeCollapsed(l: () => void) {
  collapsedListeners.add(l);
  return () => collapsedListeners.delete(l);
}
