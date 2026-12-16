import { type Project, type QueueCall, type QueueItem } from "../util";
import type { ChatStarter } from "../diff";
import { QueuedButtons } from "./QueuedButtons";
import { HoldButtons } from "./HoldButtons";
import { MoveToProject } from "./MoveToProject";
import { ChecksButtons } from "./ChecksButtons";
import { RetryButton } from "./RetryButton";
import { StartNow } from "./StartNow";
import { type Revision } from "./useRevision";
import { ChatButton } from "./ChatButton";

// The buttons for what can be done to the item in its state, then Archive and Delete; all disabled while a command
// (`running`) runs on the item.
export function BriefActions({ item, projects, call, running, revision, chat, brief, onMoved, onArchive, onDelete }: { item: QueueItem; projects: Project[]; call: QueueCall; running: string | undefined; revision: Revision; chat: ChatStarter; brief: string | null; onMoved: () => void; onArchive: () => void; onDelete: () => void }) {
  const waiting = item.state === "queued" || item.state === "hold";
  const busy = !!running;
  const cancelHold = () => (revision.setNote(""), call("unhold_queue_item", { id: item.id }));
  return (
    <div className="brief-actions">
      {item.state === "queued" && <QueuedButtons item={item} call={call} busy={busy} />}
      {item.state === "hold" && <HoldButtons note={revision.note} sending={revision.sending || busy} onCancel={cancelHold} onSend={revision.send} />}
      {waiting && <StartNow item={item} call={call} running={running} />}
      {waiting && <MoveToProject item={item} projects={projects} call={call} busy={busy} onMoved={onMoved} />}
      {item.state === "proposed" && (
        <button className="primary" disabled={busy} onClick={() => call("confirm_queue_item", { id: item.id })}>
          Add
        </button>
      )}
      {item.state === "checks" && <ChecksButtons item={item} call={call} busy={busy} />}
      <RetryButton item={item} call={call} busy={busy} />
      <ChatButton item={item} projects={projects} brief={brief} chat={chat} busy={busy} />
      <button disabled={busy} onClick={onArchive}>Archive</button>
      <button className="close" disabled={busy} onClick={onDelete}>Delete</button>
    </div>
  );
}
