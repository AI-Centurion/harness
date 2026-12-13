import { type SetStateAction, useEffect, useState } from "react";
import { QUEUE_BREAKS } from "../util";

const WIDTH_KEY = "queueWidth";
const HIDDEN_KEY = "queueHiddenProjects";
export const OPEN_WIDTH = 500;

// width: the queue's width in every project where it shows. dragged: a width under QUEUE_BREAKS.hide while a drag
// is still going, which hides the queue if the drag ends there. hidden: the projects whose queue is hidden.
export type QueueWidths = { width: number; dragged: number | null; hidden: string[] };

export function readQueueWidths(): QueueWidths {
  // An older version saved 0 for a hidden queue in every project; that queue shows again at the default width.
  const width = Number(localStorage.getItem(WIDTH_KEY)) || OPEN_WIDTH;
  return { width, dragged: null, hidden: readHiddenProjects() };
}

function readHiddenProjects(): string[] {
  try {
    const saved: unknown = JSON.parse(localStorage.getItem(HIDDEN_KEY) ?? "[]");
    return Array.isArray(saved) ? saved.filter((id) => typeof id === "string") : [];
  } catch {
    return [];
  }
}

export function shownWidth(s: QueueWidths, project: string | null): number {
  return project !== null && s.hidden.includes(project) ? 0 : (s.dragged ?? s.width);
}

// A width of 0 hides the queue of `project` only; any other width shows it.
export function resize(s: QueueWidths, project: string | null, to: number): QueueWidths {
  const others = s.hidden.filter((id) => id !== project);
  if (to <= 0) return { width: s.width, dragged: null, hidden: project === null ? s.hidden : [...others, project] };
  if (to < QUEUE_BREAKS.hide) return { width: s.width, dragged: to, hidden: others };
  return { width: to, dragged: null, hidden: others };
}

// The desktop queue's width for the selected project, 0 where its queue is hidden; kept in localStorage.
export function useQueueWidth(project: string | null) {
  const [state, setState] = useState(readQueueWidths);
  useEffect(() => localStorage.setItem(WIDTH_KEY, String(state.width)), [state.width]);
  useEffect(() => localStorage.setItem(HIDDEN_KEY, JSON.stringify(state.hidden)), [state.hidden]);
  const setQueueWidth = (next: SetStateAction<number>) =>
    setState((s) => resize(s, project, typeof next === "function" ? next(shownWidth(s, project)) : next));
  return [shownWidth(state, project), setQueueWidth] as const;
}
