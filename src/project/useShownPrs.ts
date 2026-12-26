import { useEffect } from "react";
import { type OpenTicketRow, type PrVisibility, type View, type Worker } from "../util";
import { type FolderPr } from "./folderPr";
import { type FolderRepo } from "./types";
import { usePrGrouping } from "./usePrGrouping";
import { arrangePrs, makeOpenPrTest } from "./arrangePrs";
import { type SharedRowProps } from "./ProjectSessions";
import { useFollowedState } from "../follow/screenStates";

type ShownPrsInput = {
  project: string;
  cwds: string[];
  open: boolean;
  rowKey: string;
  view: View | null;
  // The open ticket's row, null while no ticket is open.
  openTicketRow?: OpenTicketRow | null;
  workers: Worker[];
  prVisibility: (cwd: string) => PrVisibility;
  prs: FolderPr[] | undefined;
  prHere: SharedRowProps["prHere"];
  repoList: FolderRepo[];
  relevant: (p: FolderPr) => boolean;
  label: (cwd: string) => string;
};

// The pull requests the Pull requests group lists, with its Show all and grouping choices. The panel reads it too,
// so a collapsed Agents group can put each agent under its pull request's row.
export function useShownPrs({ project, cwds, open, rowKey, view, openTicketRow, workers, prVisibility, prHere, repoList, relevant, label, ...props }: ShownPrsInput) {
  const [all, setAll] = useFollowedState(`all-pull-requests:${project}:${rowKey}`, false, { ownerOnly: true });
  const [grouping, setGrouping] = usePrGrouping(project);
  // Leaving the session (another session, another project, or folding this one) folds the list back.
  useEffect(() => {
    if (open) return;
    setAll(false);
  }, [open]);
  const isOpen = makeOpenPrTest(view, rowKey, openTicketRow);
  // A pull request another project's queue item is on is listed there, unless it is the one open here.
  const prs = props.prs?.filter((p) => prHere(p.cwd, p) || isOpen(p));
  const loaded = repoList.length > 0;
  const arranged = arrangePrs({ prs, mode: prVisibility, loaded, relevant, isOpen, all, grouping, cwds, workers, repoList, label });
  return { arranged, isOpen, loaded, all, setAll, grouping, setGrouping };
}
export type ShownPrs = ReturnType<typeof useShownPrs>;
