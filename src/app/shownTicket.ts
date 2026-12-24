import type { Project, QueueItem, View } from "../util";
import { prTicket } from "./prTicket";
import type { Swept } from "./usePrSweep";
import type { useQueueState } from "./useQueueState";

type Q = ReturnType<typeof useQueueState>;

// The id of the ticket among `items` (project `project`'s queue) that the main pane is about: the one whose brief or
// agent it shows, or the one on the pull request it shows. Null when there is none, or its queue has not loaded yet.
export function shownTicket({ briefId, archivedItem, workers, view, project, items, swept }: Pick<Q, "briefId" | "archivedItem" | "workers"> & { view: View | null; project: Project; items: QueueItem[]; swept: Swept }): number | null {
  if (briefId !== null) return openedTicket(briefId, workers, items);
  return archivedItem ? null : prTicket(view, project, items, swept);
}

// The ticket of opened item `id`: itself, or, for the conversation about a Clarify ticket's questions, that ticket.
function openedTicket(id: number, workers: QueueItem[], items: QueueItem[]): number | null {
  const conversation = workers.find((w) => w.id === id && w.state === "talking" && w.spawn_kind === "clarify");
  const ticket = conversation?.parent_id ?? id;
  return items.some((i) => i.id === ticket) ? ticket : null;
}
