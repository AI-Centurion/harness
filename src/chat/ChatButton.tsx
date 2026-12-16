import { TalkIcon } from "../icons";

// "Collaborate", or "Collaborate, 3 unread".
export const collaborateLabel = (unread: number) => (unread ? `Collaborate, ${unread} unread` : "Collaborate");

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
