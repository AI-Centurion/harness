import { unreadKey, type Worker } from "../util";

// The Work group's dot for its agents: pulsing red while one is blocked, red while one asks, blue while one has
// something unread.
export const pickAgentsDot = (running: Worker[], unread: Set<string>) =>
  running.some((w) => w.agent_blocked)
    ? "blocked"
    : running.some((w) => w.agent_asking)
      ? "asking"
      : running.some((w) => unread.has(unreadKey.worker(w.id)))
        ? "unread"
        : undefined;
