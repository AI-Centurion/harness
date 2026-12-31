import { makePrOwners } from "../prHere";
import { prCache, type Project, type QueueItem, type View } from "../util";
import type { Swept } from "./usePrSweep";

// The id of the item of `items` (project `project`'s queue) on the pull request view `view` shows, or null. The pull
// request is looked up in its folder's lists for its branch and URL; one in no list yet is matched by number and folder.
export function prTicket(view: View | null, project: Project, items: QueueItem[], swept: Swept): number | null {
  if (view?.pr === undefined || view.cwd === undefined) return null;
  const { pr: number, cwd } = view;
  const listed = [...(prCache.get(cwd) ?? []), ...(swept[cwd]?.prs ?? [])].find((p) => p.number === number);
  const pr = listed ?? { number, headRefName: "", url: "" };
  const owners = makePrOwners([project], items, (c) => swept[c]?.github ?? undefined)(cwd, pr);
  // A ticket done in its lead's pull request comes after that lead.
  const sharesLeadPr = (i: QueueItem) => owners.some((l) => l.id === i.lead_id && l.pr_number === i.pr_number);
  const ordered = [...owners.filter((i) => !sharesLeadPr(i)), ...owners.filter(sharesLeadPr)];
  // An item on it now comes before one that has moved on to another branch.
  const onItNow = (i: QueueItem) => i.pr_number === number || i.branch === pr.headRefName;
  const [ticket] = [...ordered.filter(onItNow), ...ordered];
  return ticket ? ticket.id : null;
}
