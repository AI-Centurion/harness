import { useEffect, useRef, useState, type ReactNode } from "react";
import { type ArchiveTarget, type FullLimits, type Persona, QUEUE_BREAKS, type QueueBusy, type QueueCall, type QueueItem, useSavedScroll, useVerdicts } from "../util";
import type { OpenArchived } from "../metrics";
import { type IssueTracker, type RowContext } from "./rowContext";
import { type OpenTicketLink } from "./openTicketLink";
import { useQueueDrag } from "./useQueueDrag";
import { queueSections } from "./queueSections";
import { DropSection } from "./DropSection";
import { NonEmptySection } from "./NonEmptySection";
import { WorkingSection } from "./WorkingSection";
import { QueueHead } from "./QueueHead";
import { QueueReopenRow } from "./QueueReopenRow";
import { type Ahead, QueueNotices } from "./QueueNotices";
import { useScrollToAdded } from "./useScrollToAdded";
import { useScrollToOpen } from "./useScrollToOpen";
import { useArchiveOpen } from "./useArchiveOpen";
import { QueueArchive } from "./QueueArchive";

function queueClass(archive: boolean, grid: boolean, fit: boolean, width: number | null) {
  const oneCol = grid && width !== null && width < QUEUE_BREAKS.oneCol;
  return ["queue", archive && "archive-open", grid && "grid", grid && fit && "fit", oneCol && "one-col"].filter(Boolean).join(" ");
}

// The project's queue, at the right of the window, or a panel from the right on the phone. Queued, triaging and failed
// items move by dragging within Todo; nothing is dragged on the phone. Dragging one to In progress starts it as soon as
// a place is free. A selected (clicked) queued item does not start until a click elsewhere lets it go.
export function QueueColumn({
  project,
  name,
  items,
  error,
  personas,
  phone,
  width,
  open,
  prTicket,
  openLink,
  ahead,
  paused,
  limit,
  full,
  call,
  busy,
  added,
  onOpen,
  onDelete,
  onArchive,
  onPr,
  onIssue,
  issueErrors,
  unread,
  target,
  onTargetShown,
  openArchived,
  onOpenArchived,
  onNewItem,
  chat,
}: {
  // The shared chat, under the queue (chat.tsx).
  chat?: ReactNode;
  // An archived item a link was clicked to: the column opens its Archive section and the item in it.
  target: ArchiveTarget | null;
  onTargetShown: () => void;
  // The id of the archived item the middle pane shows, and what opens one there.
  openArchived: number | null;
  onOpenArchived: (o: OpenArchived) => void;
  // Keys (`unreadKey`) of the items the user has not opened, for the blue dots.
  unread: Set<string>;
  // The id of the project whose queue this is.
  project: string;
  name: string;
  items: QueueItem[];
  error: string | null;
  personas: Persona[] | null;
  phone: boolean;
  open: number | null;
  // The id of the item on the pull request the main pane shows, selected while `open` is null.
  prTicket: number | null;
  // What the main pane shows that one of a ticket's links opens; that link is brightened.
  openLink: OpenTicketLink;
  ahead: Ahead | null;
  paused: boolean;
  // How many items may be worked on at a time, and the "Agents in parallel" setting that bounds it.
  limit: [number, number] | null;
  // The limits that keep this project's queued items from starting, each shown as a sad panda on Todo's heading.
  full: FullLimits | null;
  call: QueueCall;
  // The commands running on the items and the project, whose buttons are disabled meanwhile.
  busy: QueueBusy;
  // Bumped once per item the user adds: the list scrolls to the bottom when the new item arrives.
  added: number;
  onOpen: (id: number, brief?: boolean) => void;
  onDelete: (item: QueueItem) => void;
  onArchive: (item: QueueItem) => void;
  onPr: (number: number, cwd: string) => void;
  // Opens the GitHub or Jira issue linked to an item.
  onIssue: (item: QueueItem, tracker: IssueTracker) => void;
  // Notices of completed tickets whose issue could not be marked done, above the sections.
  issueErrors?: ReactNode;
  onNewItem: () => void;
  // The dragged desktop width, or null where the queue is an overlay.
  width: number | null;
}) {
  const { drag, handlers } = useQueueDrag(items, call);
  const { archive, setArchive, archiveMounted } = useArchiveOpen(project, target);
  const [deleted, setDeleted] = useState(!!target?.deleted);
  // A discarded target is listed only with discarded items shown.
  useEffect(() => void (target?.deleted && setDeleted(true)), [target]);
  // The phone and a narrow queue show tiles, a wide one the list.
  const fit = width !== null && width < QUEUE_BREAKS.grid;
  const grid = phone || fit;
  const verdicts = useVerdicts();
  const listEl = useRef<HTMLDivElement>(null);
  useSavedScroll(listEl, `queueScroll:${project}`, items.length > 0);
  useScrollToAdded(listEl, added, items.length);
  const selected = open ?? prTicket;
  // The phone centres any selected item; the desktop brings an item into view only when a pull request selects it.
  useScrollToOpen(listEl, phone ? selected : open === null ? prTicket : null, phone ? "center" : "nearest", archive, () => setArchive(false));
  const { review, working, next, clarify, overnight } = queueSections(items);
  const env: RowContext = { items, phone, grid, open: selected, openLink, drag, unread, personas, verdicts, call, busy, onOpen, onDelete, onArchive, onPr, onIssue };

  return (
    <aside id="queue" className={queueClass(archive, grid, fit, width)} aria-label={`Queue of ${name}`} tabIndex={-1}>
      {archive ? (
        <QueueReopenRow onReopen={() => setArchive(false)} />
      ) : (
        <QueueHead
          paused={paused}
          busy={busy.project}
          onPause={() => call("set_queue_paused", { project, on: !paused })}
          onNewItem={onNewItem}
        />
      )}
      <div ref={listEl} className="queue-tickets" inert={archive} {...handlers}>
        <QueueNotices paused={paused} ahead={ahead} error={error} />
        {issueErrors}
        <NonEmptySection label="Review" dot="review" section={review} env={env} />
        <WorkingSection project={project} section={working} limit={limit} drag={drag} env={env} />
        <DropSection to="next" label="Todo" empty="Nothing waiting" section={next} drag={drag} full={full} env={env} />
        <NonEmptySection label="Clarify" dot="clarify" section={clarify} env={env} />
        <DropSection to="overnight" label="Overnight" empty="Starts after 3 am when the queue is empty" section={overnight} drag={drag} env={env} />
      </div>
      <section className="queue-section queue-archive">
        <h3>
          <button aria-expanded={archive} onClick={() => setArchive((a) => !a)}>
            Archive
          </button>
          {archive && (
            <label className="queue-archive-deleted">
              <input type="checkbox" checked={deleted} onChange={(e) => setDeleted(e.target.checked)} /> Show discarded items
            </label>
          )}
        </h3>
        <div className="queue-archive-tickets" inert={!archive}>
          {/* Mounted when first opened, so the archive is fetched only then. */}
          {archiveMounted && <QueueArchive project={project} target={target} deleted={deleted} onTargetShown={onTargetShown} openId={openArchived} onOpenArchived={onOpenArchived} env={env} />}
        </div>
      </section>
      {chat}
    </aside>
  );
}
