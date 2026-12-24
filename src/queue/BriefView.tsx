import { itemTitle, type Persona, type Project, type QueueCall, type QueueItem } from "../util";
import { useShowPane } from "../chat";
import type { ChatStarter } from "../diff";
import { ItemBadges } from "./ItemBadges";
import { hasMenus } from "./RowMeta";
import { WorkerLocationButtons } from "./WorkerLocationButtons";
import { ItemHistory } from "./ItemHistory";
import { BriefStateLine } from "./BriefStateLine";
import { useRevision } from "./useRevision";
import { useBrief } from "./useBrief";
import { BriefActions } from "./BriefActions";
import { RevisionBox } from "./RevisionBox";
import { ClarifyReason } from "./ClarifyReason";
import { BriefNotices } from "./BriefNotices";
import { AskedFor } from "./AskedFor";
import { ItemReports } from "./ItemReports";
import { BriefText } from "./BriefText";
import { AutomergeToggle } from "./AutomergeFlame";
import { inNextOrOvernight } from "./queueSections";

// An item in the middle pane: Request changes, Archive and Delete, then what the user wrote, then the brief.
export function BriefView({
  item,
  lead,
  error,
  personas,
  projects,
  call,
  running,
  chat,
  onDelete,
  onArchive,
  onMoved,
  onPr,
}: {
  item: QueueItem;
  // The ticket this one is nested under, whose worker does it.
  lead?: QueueItem;
  error: string | null;
  personas: Persona[] | null;
  projects: Project[];
  call: QueueCall;
  // The command running on the item, if any: its buttons are disabled meanwhile.
  running: string | undefined;
  chat: ChatStarter;
  onDelete: () => void;
  onArchive: () => void;
  onMoved: () => void;
  onPr: (number: number, cwd: string) => void;
}) {
  const revision = useRevision(item, call);
  const brief = useBrief(item);
  const locationButtons = <WorkerLocationButtons item={item} lead={lead} call={call} busy={!!running} />;
  useShowPane({ kind: "brief", key: String(item.id), name: itemTitle(item), pane: null });
  return (
    <div className="brief">
      <div className="brief-title">
        <AutomergeToggle item={item} call={call} busy={!!running} />
        <h2>{itemTitle(item)}</h2>
      </div>
      <BriefStateLine item={item} />
      {hasMenus(item) ? (
        <ItemBadges item={item} personas={personas} call={call} busy={!!running}>
          {locationButtons}
        </ItemBadges>
      ) : (
        <span className="queue-badges">{locationButtons}</span>
      )}
      <BriefNotices item={item} onPr={onPr} />
      <BriefActions item={item} projects={projects} call={call} running={running} revision={revision} chat={chat} brief={brief} onMoved={onMoved} onArchive={onArchive} onDelete={onDelete} />
      {item.state === "hold" && <RevisionBox revision={revision} />}
      <ClarifyReason item={item} />
      <ItemHistory item={item} />
      <AskedFor item={item} />
      <ItemReports item={item} />
      <h3>Ticket</h3>
      <BriefText key={item.id} item={item} brief={brief} call={call} running={running} editable={inNextOrOvernight(item)} />
      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
    </div>
  );
}

