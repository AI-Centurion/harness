import { type QueueItem } from "../util";
import { type CardTarget } from "./cardTargets";
import { type IssueTracker } from "./rowContext";

// One of the links along the foot of a ticket's card.
export type TicketLink = CardTarget | IssueTracker;

// What the main pane shows that one of a ticket's links opens: the ticket's brief, agent or GitHub issue by the ticket's id,
// a pull request by its number and folder, or a Jira issue by its address. Null when the pane shows none of these.
export type OpenTicketLink =
  | { link: "brief" | "agent" | "github"; item: number }
  | { link: "pr"; pr: number; cwd: string }
  | { link: "jira"; url: string }
  | null;

// Which of `item`'s links opens what the pane shows, or null when none does.
export function openLinkOf(item: QueueItem, open: OpenTicketLink): TicketLink | null {
  if (!open) return null;
  if (open.link === "pr") return item.pr_number === open.pr && item.pr_folder === open.cwd ? "pr" : null;
  if (open.link === "jira") return item.jira_url === open.url ? "jira" : null;
  return item.id === open.item ? open.link : null;
}
