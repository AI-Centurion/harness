import { TalkIcon } from "../icons";

// "Collaborate", with ", 3 unread" and ", Claude waiting" (a Slack conversation's Claude waits on the user) as they apply.
export const collaborateLabel = (unread: number, claudeWaiting = false) => ["Collaborate", unread ? `${unread} unread` : "", claudeWaiting ? "Claude waiting" : ""].filter(Boolean).join(", ");

// The red count of unread lines.
export const UnreadCount = ({ n }: { n: number }) => (n > 0 ? <span className="chat-unread">{n}</span> : null);

// The phone's top-bar button that opens the chat drawer, with the number of unread messages.
export function ChatButton({ unread, open, onOpen }: { unread: number; open: boolean; onOpen: () => void }) {
  return (
    <button className="chat-open-button" aria-label={collaborateLabel(unread)} aria-controls="chat" aria-expanded={open} onClick={onOpen}>
      <TalkIcon />
      <UnreadCount n={unread} />
    </button>
  );
}
