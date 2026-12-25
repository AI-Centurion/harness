import { itemTitle, type Persona, type QueueBusy, type QueueCall, type QueueItem, useVerdicts } from "../util";
import { type OpenTicketLink } from "./openTicketLink";
import { type QueueDrag } from "./rowClasses";

// The running items a queued item waits for, as pick-up decides it (queue.rs `to_start`): their briefs change the
// same part of a file. The back end works this out each time the list is read. Empty when nothing blocks it.
export function blockerText(item: QueueItem, items: QueueItem[]) {
  if (item.state !== "queued") return "";
  const by = items.filter((b) => item.overlaps.includes(b.id) && b.state === "working");
  return by.length ? `Waiting for ${by.map((b) => `${b.id}: ${itemTitle(b)}`).join("; ")}` : "";
}

// Only Fable conversations get `harness queue cleanup`, the one way an item gets added_by.
export function fableReason(item: QueueItem, verdicts: Verdict[]) {
  const verdict = verdicts.find((v) => v.yes && v.number === item.pr_number && v.folder === item.pr_folder);
  return [item.added_by && "Added by Fable", verdict && `Would merge by itself: ${verdict.reason}`].filter(Boolean).join(". ");
}

type Verdict = ReturnType<typeof useVerdicts>[number];

// Where the issue linked to an item lives.
export type IssueTracker = "github" | "jira";

// What every row of the queue needs from the column.
export type RowContext = {
  items: QueueItem[];
  phone: boolean;
  grid: boolean;
  open: number | null;
  openLink: OpenTicketLink;
  drag: QueueDrag | null;
  unread: Set<string>;
  personas: Persona[] | null;
  verdicts: Verdict[];
  call: QueueCall;
  busy: QueueBusy;
  onOpen: (id: number, brief?: boolean) => void;
  onDelete: (item: QueueItem) => void;
  // Opens the dialog that asks whether to close the pull request too.
  onArchive: (item: QueueItem) => void;
  // Archives at once, leaving the pull request as it is.
  onArchiveNow: (item: QueueItem) => void;
  onPr: (number: number, cwd: string) => void;
  onIssue: (item: QueueItem, tracker: IssueTracker) => void;
};
