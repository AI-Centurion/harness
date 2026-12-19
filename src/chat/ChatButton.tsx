import { TalkIcon } from "../icons";

// "2 unread conversations", or "1 unread conversation".
export const unreadConversationsText = (n: number) => `${n} unread conversation${n === 1 ? "" : "s"}`;

// "Collaborate", or "Collaborate, 2 unread conversations".
export const collaborateLabel = (unread: number) => (unread ? `Collaborate, ${unreadConversationsText(unread)}` : "Collaborate");

// The orange count of conversations with unread messages.
export const UnreadCount = ({ n }: { n: number }) => (n > 0 ? <span className="collab-unread">{n}</span> : null);

// The phone's top-bar button that opens the chat drawer, with the number of conversations with unread messages.
export function ChatButton({ unread, open, onOpen }: { unread: number; open: boolean; onOpen: () => void }) {
  return (
    <button className="chat-open-button" aria-label={collaborateLabel(unread)} aria-controls="chat" aria-expanded={open} onClick={onOpen}>
      <TalkIcon />
      <UnreadCount n={unread} />
    </button>
  );
}
