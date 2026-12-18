import { useEffect, useState } from "react";
import { usePolled } from "../chat/useChats";
import { invoke } from "../transport";
import { type SlackMessage, type SlackThread } from "./types";

// The open Slack tabs, read every 3 seconds while `owner` (never for a guest or a reader: Slack text is the owner's
// alone), the one picked (null while a chat's tab is; the first when `first` and none is), and its messages. A picked
// tab that is `showing` is marked read.
export function useSlackThreads(owner: boolean, showing: boolean, first: boolean) {
  const [tick, setTick] = useState(0);
  const threads = usePolled<SlackThread[]>("slack_threads", owner ? {} : null, tick).value ?? [];
  const [picked, setPicked] = useState<number | null>(null);
  const current = threads.find((t) => t.id === picked) ?? (first ? (threads[0] ?? null) : null);
  const read = usePolled<SlackMessage[]>("slack_thread_messages", current && { id: current.id }, tick).value;
  const unread = current && showing ? current.unread : 0;
  useEffect(() => {
    if (current && unread > 0) invoke("read_slack_thread", { id: current.id }).then(() => setTick((t) => t + 1), () => {});
  }, [current, unread]);
  const end = async (id: number) => {
    await invoke("end_slack_thread", { id });
    if (id === picked) setPicked(null);
    setTick((t) => t + 1);
  };
  // Brings Claude in, or gives it the unseen messages: only ever on the user's button.
  const tellClaude = async (command: "bring_claude_into_slack_thread" | "update_slack_claude", id: number) => {
    await invoke(command, { id });
    setTick((t) => t + 1);
  };
  const bringIn = (id: number) => tellClaude("bring_claude_into_slack_thread", id);
  const update = (id: number) => tellClaude("update_slack_claude", id);
  return { threads, current, messages: current ? (read ?? []) : [], pick: setPicked, end, bringIn, update };
}

export type SlackThreadsState = ReturnType<typeof useSlackThreads>;
