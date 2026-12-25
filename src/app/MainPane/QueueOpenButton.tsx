import { QueueIcon } from "../../icons";
import { UnreadCount, unreadConversationsText } from "../../chat/ChatButton";

// Opens the project's queue: the outlined count is its items waiting under Todo, Clarify or Overnight; the orange one
// counts the collaborations with unread messages, which show under the queue.
export function QueueOpenButton({ name, queue, collabUnread, open, onOpen }: { name: string; queue: number; collabUnread: number; open: boolean; onOpen: () => void }) {
  const label = `Queue of ${name}${collabUnread > 0 ? `, ${unreadConversationsText(collabUnread)}` : ""}`;
  return (
    <button className="queue-open-button" aria-label={label} aria-controls="queue" aria-expanded={open} onClick={onOpen}>
      <QueueIcon />
      {queue > 0 && <span className="queue-count">{queue}</span>}
      <UnreadCount n={collabUnread} />
    </button>
  );
}
