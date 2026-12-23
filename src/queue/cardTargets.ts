import { type QueueItem } from "../util";
import { isUnreadItem } from "./ItemOrbs";
import { openItemPr } from "./rowClasses";
import { type RowContext } from "./rowContext";

export type CardTarget = "brief" | "agent" | "pr";

// What a click on the card opens: an archived item opens its brief; an item whose agent asks the user or works opens that agent, or the conversation
// that asks the triager's questions; an item whose work is done opens its pull request, unless it is unread: opening the
// pull request does not mark the item read, so an unread one opens what does; any other item opens its brief.
export function cardTarget(item: QueueItem, unread: Set<string>): CardTarget {
  if (item.archived_at) return "brief";
  if (item.state === "clarify" || item.state === "working") return "agent";
  if (item.state !== "checks" && item.state !== "review") return "brief";
  if (item.pr_number && !isUnreadItem(item, unread)) return "pr";
  return item.state === "checks" ? "agent" : "brief";
}

export function showItem(item: QueueItem, env: RowContext) {
  const target = cardTarget(item, env.unread);
  if (target === "pr") openItemPr(item, env.onPr);
  else if (target === "brief") env.onOpen(item.id, true);
  else env.onOpen(item.id);
}

const TARGET_HINT: Record<CardTarget, string> = { brief: "Show the ticket", agent: "Show the agent", pr: "Show the pull request" };

export function showItemHint(item: QueueItem, unread: Set<string>) {
  if (item.state === "clarify") return "Show the conversation";
  return TARGET_HINT[cardTarget(item, unread)];
}
