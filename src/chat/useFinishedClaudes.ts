import { useEffect, useState } from "react";
import { type QueueItem } from "../util";
import { type ConversationWithClaude } from "./conversationClaude";

// What was last seen of a Slack, WhatsApp or text tab's Claude: its queue item, whether it was working, and whether it stopped working
// since the tab was last open.
type ClaudeSeen = { agentItem: number; working: boolean; finished: boolean };
type ClaudesSeen = Record<number, ClaudeSeen>;

const loadSeen = (storageKey: string): ClaudesSeen => {
  try {
    return JSON.parse(localStorage.getItem(storageKey) || "{}") || {};
  } catch {
    return {};
  }
};

// The ids of one service's tabs whose Claude, one of the queue's `workers`, stopped working since the tab was last open:
// on screen, the tab `onScreen`, it has none. Kept under `storageKey` across a restart, so a Claude that finishes while the app is closed
// counts too. `threads` is null until the tabs are read; a tab whose Claude is not among `workers` keeps what was seen.
export function useFinishedClaudes(threads: ConversationWithClaude[] | null, workers: QueueItem[], onScreen: number | null, storageKey: string) {
  const [seen, setSeen] = useState(() => loadSeen(storageKey));
  useEffect(() => {
    if (threads === null) return;
    const next = nextSeen(seen, threads, workers, onScreen);
    if (JSON.stringify(next) === JSON.stringify(seen)) return;
    localStorage.setItem(storageKey, JSON.stringify(next));
    setSeen(next);
  }, [threads, workers, onScreen, seen]);
  return new Set((threads || []).filter((t) => seen[t.id]?.agentItem === t.agent_item && seen[t.id].finished).map((t) => t.id));
}

// What is seen now of each open tab's Claude; closed tabs and tabs without a Claude drop out.
function nextSeen(seen: ClaudesSeen, threads: ConversationWithClaude[], workers: QueueItem[], onScreen: number | null) {
  const next: ClaudesSeen = {};
  for (const t of threads) {
    const now = seeTabClaude(t, seen[t.id], workers, onScreen);
    if (now) next[t.id] = now;
  }
  return next;
}

// What is seen now of the Claude of tab `t`, given `last`, what was seen in the tab before: nothing without a Claude,
// and `last` while the Claude is not among `workers`. A Claude first seen idle has not finished.
function seeTabClaude(t: ConversationWithClaude, last: ClaudeSeen | undefined, workers: QueueItem[], onScreen: number | null): ClaudeSeen | undefined {
  if (t.agent_item === null) return undefined;
  const before = last?.agentItem === t.agent_item ? last : undefined;
  const worker = workers.find((w) => w.id === t.agent_item);
  if (!worker) return before;
  return { agentItem: t.agent_item, working: worker.agent_working, finished: t.id !== onScreen && hasFinished(before, worker) };
}

// Whether a Claude, `worker` now and `before` when last seen, finished since its tab was last open: it was marked
// so, or it was working and has stopped.
const hasFinished = (before: ClaudeSeen | undefined, worker: QueueItem) => !!before?.finished || (!!before?.working && !worker.agent_working);
