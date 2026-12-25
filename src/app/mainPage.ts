import type { OpenArchived } from "../metrics";
import type { View } from "../util";

// Everything the main pane can show: a history entry's page, which Back and Cmd+[ show again.
export type MainPage = {
  project: string | null;
  view: View | null;
  brief: number | null;
  showBrief: boolean;
  archived: OpenArchived | null;
};

// A page as a history entry holds it; entries written before briefs and archived items were part of a page lack them.
export const readPage = (p: Partial<MainPage>): MainPage => ({ project: p.project ?? null, view: p.view ?? null, brief: p.brief ?? null, showBrief: !!p.showBrief, archived: p.archived ?? null });

// The archived item counts by its id, so a reloaded copy of it is the same page.
export const mainPageKey = (p: MainPage) => JSON.stringify({ ...p, archived: p.archived?.item.id ?? null });

export const samePage = (entryPage: Partial<MainPage> | undefined, page: MainPage) => !!entryPage && mainPageKey(readPage(entryPage)) === mainPageKey(page);
