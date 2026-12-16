import { useEffect, useState } from "react";
import { poll } from "../transport";

// The Assistant's Claude Code session, as `assistant_state` returns it: `pane` is null while a choice shows in its
// terminal, and `transcript` until its first message is written.
export type AssistantState = { pane: string | null; transcript: string | null; working: boolean };

// Meta's state, polled every second once its session exists (`session`); null until the first answer. An error keeps
// the last state, as LogView keeps its last log.
export function useAssistantState(session: string | null) {
  const [state, setState] = useState<AssistantState | null>(null);
  useEffect(() => {
    if (!session) return;
    let stopped = false;
    const load = () => poll<AssistantState | null>("assistant_state").then((s) => !stopped && setState(s), () => {});
    load();
    const timer = setInterval(load, 1000);
    return () => {
      stopped = true;
      clearInterval(timer);
    };
  }, [session]);
  return state;
}
