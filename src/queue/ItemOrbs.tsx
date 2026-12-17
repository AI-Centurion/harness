import { type QueueItem, unreadKey } from "../util";
import { Dot } from "./Dot";
import { AgentDot } from "./AgentDot";

// An item that asks the user something: its agent asks, or the triager has questions.
export const asksUser = (item: QueueItem) => item.agent_asking || item.state === "clarify";

// Whether the item shows its blue dot: `unread` holds the `unreadKey` of each item the user has not opened.
export const isUnreadItem = (item: QueueItem, unread: Set<string>) => unread.has(unreadKey.item(item.id));

// The orbs left of a card's border: red where it waits on the user, blue where it is unread. A card with neither has no
// gutter, so it sits further left.
export function ItemOrbs({ item, unread }: { item: QueueItem; unread: Set<string> }) {
  if (!hasOrb(item, unread)) return null;
  return (
    <span className="gutter">
      <AgentDot asking={asksUser(item)} blocked={item.agent_blocked} />
      {isUnreadItem(item, unread) && <Dot kind="unread" />}
    </span>
  );
}

export const hasOrb = (item: QueueItem, unread: Set<string>) =>
  asksUser(item) || !!item.agent_blocked || isUnreadItem(item, unread);
