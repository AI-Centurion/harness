import { TalkIcon } from "../icons";

// "2 unread conversations", or "1 unread conversation".
export const unreadConversationsText = (n: number) => `${n} unread conversation${n === 1 ? "" : "s"}`;

// What a Slack conversation's Claude has for the user: it asks or is blocked, or it stopped working since the tab was last open.
export type ClaudeNews = "asking" | "finished" | null;
const CLAUDE_NEWS_TEXT = { asking: "Claude is waiting for you", finished: "Claude finished" };

// What a tab's dot stands for: "3 unread", "Claude is waiting for you", "Claude finished", one of those with the unread
// count, or "".
export const tabDotLabel = (unread: number, claudeNews: ClaudeNews) => [unread ? `${unread} unread` : "", claudeNews ? CLAUDE_NEWS_TEXT[claudeNews] : ""].filter(Boolean).join(", ");

// "Collaborate", or "Collaborate, " and what its marks stand for: "2 unread conversations", "Claude needs you" (a Slack
// conversation with a Claude has a red dot), or both.
export const collaborateLabel = (unread: number, claudeNeedsYou = false) => ["Collaborate", unread ? unreadConversationsText(unread) : "", claudeNeedsYou ? "Claude needs you" : ""].filter(Boolean).join(", ");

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
