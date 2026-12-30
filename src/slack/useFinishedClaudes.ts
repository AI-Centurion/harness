import { useEffect, useState } from "react";
import { type QueueItem } from "../util";
import { type SlackThread } from "./types";

const STORAGE_KEY = "slackClaudeFinished";

// What was last seen of a Slack tab's Claude: its queue item, whether it was working, and whether it stopped working
// since the tab was last open.
type ClaudeSeen = { agentItem: number; working: boolean; finished: boolean };
type ClaudesSeen = Record<number, ClaudeSeen>;

const loadSeen = (): ClaudesSeen => {
  try {
    return JSON.parse(localStorage.getItem(STORAGE_KEY) || "{}") || {};
  } catch {
    return {};
  }
};

// The ids of the Slack tabs whose Claude, one of the queue's `workers`, stopped working since the tab was last open:
// on screen, the tab `onScreen`, it has none. Kept across a restart, so a Claude that finishes while the app is closed
// counts too. `threads` is null until the tabs are read; a tab whose Claude is not among `workers` keeps what was seen.
export function useFinishedClaudes(threads: SlackThread[] | null, workers: QueueItem[], onScreen: number | null) {
  const [seen, setSeen] = useState(loadSeen);
  useEffect(() => {
    if (threads === null) return;
    const next = nextSeen(seen, threads, workers, onScreen);
    if (JSON.stringify(next) === JSON.stringify(seen)) return;
    localStorage.setItem(STORAGE_KEY, JSON.stringify(next));
    setSeen(next);
  }, [threads, workers, onScreen, seen]);
  return new Set((threads || []).filter((t) => seen[t.id]?.agentItem === t.agent_item && seen[t.id].finished).map((t) => t.id));
}

// What is seen now of each open tab's Claude; closed tabs and tabs without a Claude drop out. A Claude first seen idle
// has not finished.
function nextSeen(seen: ClaudesSeen, threads: SlackThread[], workers: QueueItem[], onScreen: number | null) {
  const next: ClaudesSeen = {};
  for (const t of threads) {
    if (t.agent_item === null) continue;
    const before = seen[t.id]?.agentItem === t.agent_item ? seen[t.id] : undefined;
    const worker = workers.find((w) => w.id === t.agent_item);
    if (!worker) {
      if (before) next[t.id] = before;
      continue;
    }
    const stopped = !!before?.working && !worker.agent_working;
    next[t.id] = { agentItem: t.agent_item, working: worker.agent_working, finished: t.id !== onScreen && (!!before?.finished || stopped) };
  }
  return next;
}
