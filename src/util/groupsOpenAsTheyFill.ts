import { collapsed, NEW_PROJECT_MARK, replaceCollapsed, toggleCollapsed } from "./collapsed";
import type { Project } from "./types";

// How long after a new project gets its first context its shut groups open as their rows arrive: long enough for
// GitHub's pull requests and issues, which come seconds after the folder's own branches.
const FILLING_MS = 120_000;
// Groups that open within this long of each other in one project open one after another.
const TOGETHER_MS = 400;

// The projects whose groups open as they fill, and until when.
const fillingUntil = new Map<string, number>();
// Groups the user opened or shut while their project was filling: they stay as the user left them.
const leftByHand = new Set<string>();
// Groups that opened as they filled, by `<project id>/<group name>`: when they opened and their place in the
// group that opened together, which staggers their animation. A group leaves it when the user toggles it.
export const openedAsFilled = new Map<string, { at: number; place: number }>();

// Starts the filling of each new project that now has a context, once: its mark goes, and is saved.
export function startFilling(projects: Project[]) {
  const started = projects.filter((p) => p.project_contexts.length && collapsed.includes(`${p.id}/${NEW_PROJECT_MARK}`)).map((p) => p.id);
  if (!started.length) return;
  for (const id of started) fillingUntil.set(id, Date.now() + FILLING_MS);
  void replaceCollapsed((list) => list.filter((n) => !started.some((id) => n === `${id}/${NEW_PROJECT_MARK}`)));
}

// Opens a shut group whose rows just arrived, while its project is filling and the user has not toggled it.
export function openFilledGroup(project: string, name: string) {
  const key = `${project}/${name}`;
  const now = Date.now();
  const until = fillingUntil.get(project);
  if (until === undefined || until < now || leftByHand.has(key) || !collapsed.includes(key)) return;
  const together = [...openedAsFilled].filter(([k, o]) => k.startsWith(`${project}/`) && now - o.at < TOGETHER_MS);
  openedAsFilled.set(key, { at: now, place: together.length });
  void replaceCollapsed((list) => list.filter((n) => n !== key));
}

// A click on a group's heading: the group stays as the user leaves it.
export function toggleGroup(key: string) {
  leftByHand.add(key);
  openedAsFilled.delete(key);
  return toggleCollapsed(key);
}
