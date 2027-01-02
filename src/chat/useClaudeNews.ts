import { agentWaits } from "../queue/AgentDot";
import { type QueueItem } from "../util";
import { type ConversationWithClaude } from "./conversationClaude";
import { useFinishedClaudes } from "./useFinishedClaudes";

// Which of one service's open tabs, `conversations` (null until read), need the user because of their Claude, one of the
// queue's `workers`: `asking`, the ids of those whose Claude has the sidebar's red dot; `finished`, those whose Claude
// stopped working since the tab was last open (`onScreen`: the tab that is, kept under `storageKey`); `waiting`, those,
// and those with a Claude and unread messages; `anyWaiting`: whether any is.
export function useClaudeNews(conversations: ConversationWithClaude[] | null, workers: QueueItem[], onScreen: number | null, storageKey: string) {
  const open = conversations || [];
  const asking = new Set(open.filter((t) => workers.some((w) => w.id === t.agent_item && agentWaits(w))).map((t) => t.id));
  const finished = useFinishedClaudes(conversations, workers, onScreen, storageKey);
  const waiting = new Set(open.filter((t) => asking.has(t.id) || finished.has(t.id) || (t.agent_item !== null && t.unread > 0)).map((t) => t.id));
  return { asking, finished, waiting, anyWaiting: waiting.size > 0 };
}
export type ClaudeNewsByTab = ReturnType<typeof useClaudeNews>;
