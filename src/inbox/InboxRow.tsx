import type { Conversation } from "./types";

// The Inbox row at the top of the sidebar, with the number of unread conversations that are not muted.
export function InboxRow({ conversations, open, onOpen }: { conversations: Conversation[]; open: boolean; onOpen: () => void }) {
  const unread = conversations.filter((c) => c.unread > 0 && !c.muted).length;
  return (
    <nav className="inbox-row" aria-label="Inbox">
      <button aria-current={open} onClick={onOpen}>
        Inbox {unread > 0 && <span className="inbox-unread" aria-label={`${unread} unread`}>{unread}</span>}
      </button>
    </nav>
  );
}
