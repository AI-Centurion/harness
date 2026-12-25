import { useEffect } from "react";
import { invoke } from "../transport";

// How often a Slack tab whose reply box has focus is read from Slack, between the back end's polls every 45 seconds.
export const FOCUSED_REFRESH_MS = 5000;

// While `focused`, reads the Slack tab `threadId`'s new messages from Slack at once and then every few seconds, skipping
// a tick while the last read is still running. The tab's messages are polled as before, so they show the new ones; a
// read that fails is left to the next one, or to the back end's poll.
export function useFocusedRefresh(threadId: number, focused: boolean) {
  useEffect(() => {
    if (!focused) return;
    let running = false;
    const refresh = () => {
      if (running) return;
      running = true;
      invoke("refresh_slack_thread", { id: threadId })
        .catch(() => {})
        .finally(() => (running = false));
    };
    refresh();
    const timer = setInterval(refresh, FOCUSED_REFRESH_MS);
    return () => clearInterval(timer);
  }, [threadId, focused]);
}
