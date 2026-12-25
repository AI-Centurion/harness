import { TalkIcon } from "../icons";

// "2 unread conversations", or "1 unread conversation".
export const unreadConversationsText = (n: number) => `${n} unread conversation${n === 1 ? "" : "s"}`;

// What a tab's dot stands for: "3 unread", "Claude waiting" (a Slack conversation's Claude waits on the user), both, or "".
export const tabDotLabel = (unread: number, claudeWaiting: boolean) => [unread ? `${unread} unread` : "", claudeWaiting ? "Claude waiting" : ""].filter(Boolean).join(", ");

// "Collaborate", or "Collaborate, " and what its marks stand for: "2 unread conversations", "Claude waiting", or both.
export const collaborateLabel = (unread: number, claudeWaiting = false) => ["Collaborate", unread ? unreadConversationsText(unread) : "", claudeWaiting ? "Claude waiting" : ""].filter(Boolean).join(", ");

// The orange count of conversations with unread messages.
export const UnreadCount = ({ n }: { n: number }) => (n > 0 ? <span className="collab-unread">{n}</span> : null);

// The phone's top-bar button that opens the chat drawer, with the number of conversations with unread messages.
export function ChatButton({ unread, open, onOpen }: { unread: number; open: boolean; onOpen: () => void }) {
  return (
    <button className="chat-open-button" data-follow-allowed aria-label={collaborateLabel(unread)} aria-controls="chat" aria-expanded={open} onClick={onOpen}>
      <TalkIcon />
      <UnreadCount n={unread} />
    </button>
  );
}
