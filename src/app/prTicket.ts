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
  return pickTicketId(putLeadsFirst(owners), number, pr.headRefName);
}

// `owners` with each ticket done in its lead's pull request moved after that lead.
function putLeadsFirst(owners: QueueItem[]) {
  const sharesLeadPr = (i: QueueItem) => owners.some((l) => l.id === i.lead_id && l.pr_number === i.pr_number);
  return [...owners.filter((i) => !sharesLeadPr(i)), ...owners.filter(sharesLeadPr)];
}

// The id of the first of `owners` on pull request `number` (branch `branch`) now, as an item on it now comes before one
// that has moved on to another branch; else of the first of them; null for none.
function pickTicketId(owners: QueueItem[], number: number, branch: string) {
  const onItNow = (i: QueueItem) => i.pr_number === number || i.branch === branch;
  const [ticket] = [...owners.filter(onItNow), ...owners];
  return ticket ? ticket.id : null;
}
