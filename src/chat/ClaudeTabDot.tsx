import { type ClaudeNews, tabDotLabel } from "./ChatButton";
import { type ConversationWithClaude } from "./conversationClaude";
import { type ClaudeNewsByTab } from "./useClaudeNews";

// The dot on the tab of a conversation that can have a Claude, named for what it stands for: unread messages, a Claude
// that asks or finished, or both. Red while it waits for the user, else orange.
export function ClaudeTabDot({ conversation: { id, unread }, news }: { conversation: ConversationWithClaude; news: Pick<ClaudeNewsByTab, "asking" | "finished" | "waiting"> }) {
  const claudeNews: ClaudeNews = news.asking.has(id) ? "asking" : news.finished.has(id) ? "finished" : null;
  const label = tabDotLabel(unread, claudeNews);
  return label ? <span className={news.waiting.has(id) ? "chat-tab-dot claude-needs-you" : "chat-tab-dot"} role="img" aria-label={label} /> : null;
}
