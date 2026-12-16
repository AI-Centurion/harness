import { createContext, useContext, useEffect } from "react";
import { type PaneKind } from "./types";

// What the main pane shows: `key` names it to the back end (panes.rs), `name` to people, and `pane` is the tmux pane
// of a conversation's agent, which Send to Claude types into.
export type ShownPane = { kind: PaneKind; key: string; name: string; pane: string | null };
export const ShownPaneContext = createContext<[ShownPane | null, (shown: ShownPane | null) => void]>([null, () => {}]);
export const useShownPane = () => useContext(ShownPaneContext)[0];

// Tells the chat that `shown` is shown, until it is not.
export function useShowPane(shown: ShownPane | null) {
  const set = useContext(ShownPaneContext)[1];
  const key = shown && JSON.stringify(shown);
  useEffect(() => {
    if (!key) return;
    set(JSON.parse(key) as ShownPane);
    return () => set(null);
  }, [key]);
}

// The key of a conversation's log: its session, and its transcript where that differs (panes.rs log_key).
export const logKey = (sessionId: string, transcript: string) => (sessionId === transcript ? sessionId : `${sessionId}/${transcript}`);
