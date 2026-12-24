import type { ReactNode } from "react";
import { itemTitle, phoneLayout, type Persona, type Project, QUEUE_BREAKS, type View } from "../util";
import { QueueColumn } from "../queue";
import { IssueErrors } from "../queue/IssueErrors";
import type { OpenTicketLink } from "../queue/openTicketLink";
import { ResizeHandle } from "./ResizeHandle";
import type { Setter } from "./types";
import type { useQueueState } from "./useQueueState";
import { queueLayout, type usePhoneDrawers } from "./usePhoneDrawers";
import type { useWaiting } from "./useWaiting";

type D = ReturnType<typeof usePhoneDrawers>;
type Q = ReturnType<typeof useQueueState>;
type W = ReturnType<typeof useWaiting>;

// The queue column at the right, a drawer in narrow windows: its backdrop, its resize handle and the column.
export function QueuePane({ context, queueOpen, closeQueue, queueWidth, setQueueWidth, queueHere, queueError, setQueueError, queueListError, personas, briefId, prTicket, openBrief, queueAhead, queuePaused, queueLimit, queueFull, queueCall, queueBusy, queueAdded, setDeleteItem, setArchiveItem, setSelectedId, setView, unread, archiveTarget, setArchiveTarget, archivedItem, openArchived, openNewItem, openLink, chat }: {
  context: Project;
  queueOpen: boolean;
  closeQueue: D["closeQueue"];
  queueWidth: number;
  setQueueWidth: D["setQueueWidth"];
  queueHere: Q["queueHere"];
  queueError: Q["queueError"];
  setQueueError: Q["setQueueError"];
  queueListError: Q["queueListError"];
  personas: Persona[] | null;
  briefId: Q["briefId"];
  // The id of the queue item on the pull request the main pane shows (prTicket.ts), or null.
  prTicket: number | null;
  openBrief: (id: number, brief?: boolean) => void;
  queueAhead: Q["queueAhead"];
  queuePaused: Q["queuePaused"];
  queueLimit: Q["queueLimit"];
  queueFull: Q["queueFull"];
  queueCall: Q["queueCall"];
  queueBusy: Q["queueBusy"];
  queueAdded: D["queueAdded"];
  setDeleteItem: Q["setDeleteItem"];
  setArchiveItem: Q["setArchiveItem"];
  setSelectedId: Setter<string | null>;
  setView: Setter<View | null>;
  unread: W["unread"];
  archiveTarget: Q["archiveTarget"];
  setArchiveTarget: Q["setArchiveTarget"];
  archivedItem: Q["archivedItem"];
  openArchived: Q["openArchived"];
  openNewItem: Q["openNewItem"];
  openLink: OpenTicketLink;
  chat?: ReactNode;
}) {
  return (
    <>
      {queueOpen && <div className="queue-backdrop" onClick={closeQueue} />}
      {/* min 1, not 0: the handle stays mounted while a drag hides the queue, so the drag can widen it again. */}
      {queueWidth > 0 && (
        <ResizeHandle label="Queue width" side="right" value={queueWidth} min={1} max={750} set={setQueueWidth} done={() => setQueueWidth((w) => (w < QUEUE_BREAKS.hide ? 0 : w))} />
      )}
      <QueueColumn
        project={context.id}
        name={context.name}
        items={queueHere}
        error={queueError ?? queueListError}
        personas={personas}
        phone={phoneLayout.matches}
        width={queueLayout.matches ? null : queueWidth}
        open={briefId}
        prTicket={archivedItem ? null : prTicket}
        openLink={openLink}
        ahead={queueAhead}
        paused={queuePaused}
        limit={queueLimit}
        full={queueFull}
        call={queueCall}
        busy={queueBusy}
        added={queueAdded}
        onOpen={(id, brief) => (openBrief(id, brief), closeQueue())}
        onDelete={(item) => (setQueueError(null), setDeleteItem(item))}
        onArchive={(item) => (setQueueError(null), setArchiveItem(item))}
        onPr={(pr, cwd) => (setSelectedId(context.id), setView({ session: "project", pr, cwd }), closeQueue())}
        onIssue={(item, tracker) => {
          setSelectedId(context.id);
          setView({ session: "project", label: itemTitle(item), ...(tracker === "jira" ? { jiraIssue: item.jira_url! } : { ticketIssue: item.id }) });
          closeQueue();
        }}
        issueErrors={<IssueErrors project={context.id} />}
        unread={unread(context)}
        target={archiveTarget}
        onTargetShown={() => setArchiveTarget(null)}
        openArchived={archivedItem?.item.id ?? null}
        onOpenArchived={(o) => (openArchived(o), closeQueue())}
        onNewItem={openNewItem}
        chat={chat}
      />
    </>
  );
}
