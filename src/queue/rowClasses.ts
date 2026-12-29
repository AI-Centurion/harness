import { openLink, type QueueItem } from "../util";
import { DOT_LABELS } from "./Dot";
import { CATEGORY_LABEL, QUEUE_LABEL } from "./labels";
import { asksUser, isUnreadItem } from "./ItemOrbs";

// The item being dragged and where it would land: before the row `before`, or at the bottom of section `to`; or nested
// under the row `nest`.
export type QueueDrag = { id: number; before: number | null; to: string; nest?: number };

function pauseClass(item: QueueItem) {
  return item.paused ? "paused" : "";
}

function dragClass(id: number, drag: QueueDrag | null) {
  if (drag?.id === id) return "dragging";
  if (drag?.nest === id) return "nest-drop";
  return drag?.before === id ? "drop" : "";
}

export function rowClass(item: QueueItem, movable: boolean, drag: QueueDrag | null, open: number | null, orb: boolean, nested = false) {
  return [orb && "has-orb", "queue-item", nested && "nested", item.state, item.model === "fable" && "fable", pauseClass(item), movable && "movable", dragClass(item.id, drag), open === item.id && "open"].filter(Boolean).join(" ");
}

export function tileTitle(item: QueueItem, unread: Set<string>) {
  const kind = item.category && CATEGORY_LABEL[item.category];
  return [`T${item.id}`, item.agent_blocked || (asksUser(item) && DOT_LABELS.asking), isUnreadItem(item, unread) && "Unread", QUEUE_LABEL[item.state], kind, item.model, item.persona, item.size, item.automerge_stop_reason && `Automerge stopped: ${item.automerge_stop_reason}`].filter(Boolean).join(", ");
}

// An item's pull request: in Harness when its folder, or another folder that is a checkout of its repository, is on
// this Mac, else in the browser.
export function openItemPr(item: QueueItem, onPr: (number: number, cwd: string) => void) {
  if (item.pr_folder) onPr(item.pr_number!, item.pr_folder);
  else if (item.pr_url) openLink(item.pr_url);
}
