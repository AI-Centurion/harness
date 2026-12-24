import type { View } from "../util";
import type { OpenTicketLink } from "../queue/openTicketLink";
import type { useQueueState } from "./useQueueState";

type Q = ReturnType<typeof useQueueState>;

// Which ticket link opens what the main pane shows, checked in the order MainPane picks its content: a worker's page,
// then a brief, then an archived ticket, then the view's Jira issue, ticket issue or pull request. `ticket` is the ticket
// the pane is about (shownTicket.ts).
export function paneTicketLink({ openWorker, ticket, briefId, briefItem, archivedItem, metricsShown, view }: Pick<Q, "openWorker" | "briefId" | "briefItem" | "archivedItem" | "metricsShown"> & { ticket: number | null; view: View | null }): OpenTicketLink {
  if (briefId !== null && openWorker?.worker_session_id) return ticket === null ? null : { link: "agent", item: ticket };
  // A brief id with no item behind it shows "This item is no longer in the queue".
  if (briefId !== null) return briefItem ? { link: "brief", item: briefId } : null;
  if (archivedItem) return { link: "brief", item: archivedItem.item.id };
  if (metricsShown || !view || view.run !== undefined) return null;
  if (view.jiraIssue !== undefined) return { link: "jira", url: view.jiraIssue };
  if (view.ticketIssue !== undefined) return { link: "github", item: view.ticketIssue };
  const otherPage = view.file !== undefined || view.artifact !== undefined || view.issue !== undefined || view.timer !== undefined;
  if (view.pr !== undefined && view.cwd !== undefined && !otherPage) return { link: "pr", pr: view.pr, cwd: view.cwd };
  return null;
}
