import { type OpenTicketRow, type PrVisibility, type View, type Worker, workOn } from "../util";
import { type FolderPr } from "./folderPr";
import { groupPrs, type PrGrouping } from "./groupPrs";
import { filterPrs } from "./prFilters";
import { hasWorkingAgent } from "./agentPrs";
import { type FolderRepo } from "./types";

// Whether a pull request is the open one: the open ticket's while a ticket is open (`openTicketRow`), which covers the
// view, else the one open in the view when the view is this row's.
export function makeOpenPrTest(view: View | null, rowKey: string, openTicketRow: OpenTicketRow | null = null) {
  const viewPr = view?.session === rowKey && view.pr !== undefined ? { number: view.pr, cwd: view.cwd } : undefined;
  const openPr = openTicketRow ? openTicketRow.pr : viewPr;
  return (p: FolderPr) => openPr?.number === p.number && openPr.cwd === p.cwd;
}

// All listed pull requests, not only the first few, so titles do not shift when the list expands.
const needsMarkGap = (shownPrs: FolderPr[] | undefined, workers: Worker[]) =>
  !!shownPrs && shownPrs.some((p) => p.checks.state !== "none" || p.mergeable === "CONFLICTING" || workOn(workers, p.headRefName).length > 0);

type PrArrangement = {
  prs: FolderPr[] | undefined;
  mode: (cwd: string) => PrVisibility;
  loaded: boolean;
  relevant: (p: FolderPr) => boolean;
  isOpen: (p: FolderPr) => boolean;
  all: boolean;
  grouping: PrGrouping;
  cwds: string[];
  workers: Worker[];
  repoList: FolderRepo[];
  label: (cwd: string) => string;
};

// The pull requests the list shows, grouped and nested, with the group's count and dot.
export function arrangePrs({ prs, mode, loaded, relevant, isOpen, all, grouping, cwds, workers, repoList, label }: PrArrangement) {
  // Expanded, every pull request is listed already: keeping the open one too would move it up among the relevant ones.
  const shownPrs = filterPrs(prs, mode, loaded, all ? relevant : (p) => relevant(p) || isOpen(p), all);
  // The open pull request stays listed, but does not take the button away when it is one Show fewer would hide.
  const hasOthers = !!prs && loaded && prs.some((p) => mode(p.cwd) === "relevant" && !relevant(p));
  // Ready to merge, while no agent on it is mid-turn.
  const ready = (p: FolderPr) => relevant(p) && !!p.readyToMerge && !hasWorkingAgent(p, workers, repoList);
  const nested = shownPrs && groupPrs(shownPrs, grouping, cwds, label);
  return {
    visible: nested,
    hasOthers,
    ready,
    count: nested?.length,
    dot: shownPrs?.some(ready) ? ("ready" as const) : undefined,
    markGap: needsMarkGap(shownPrs, workers),
  };
}
export type ArrangedPrs = ReturnType<typeof arrangePrs>;
