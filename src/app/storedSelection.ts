import { readView, type View } from "../util";

// Where an older version kept the ids of the projects set to production quality, now in the database.
export const PRODUCTION_QUALITY_KEY = "productionQuality";

export function readIds(key: string): string[] {
  try {
    return JSON.parse(localStorage.getItem(key) ?? "[]");
  } catch {
    return [];
  }
}

// shortcut: lives in the webview's localStorage, not the database, so it does not follow the
// projects to another machine; move it into the projects table if that matters. A stale id needs no check: the selection is
// looked up in the project and session lists on every render, so it simply matches nothing.
export const SELECTION_KEY = "selection";

// The project, view and queue item (`brief`, its brief or worker) open when the app last ran.
export function readSelection(): { project: string | null; view: View | null; brief: number | null } {
  try {
    const s = JSON.parse(localStorage.getItem(SELECTION_KEY) ?? "null");
    return { project: typeof s?.project === "string" ? s.project : null, view: readView(s?.view), brief: Number.isSafeInteger(s?.brief) ? s.brief : null };
  } catch {
    return { project: null, view: null, brief: null };
  }
}
