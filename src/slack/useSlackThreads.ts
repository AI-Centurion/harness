import { useEffect, useState } from "react";
import { usePolled } from "../chat/useChats";
import { useKnock } from "../app/useChimes";
import { invoke } from "../transport";
import { agentWaits } from "../queue/AgentDot";
import { openAgent, type QueueItem } from "../util";
import { type SlackMessage, type SlackThread } from "./types";

// The open Slack tabs, read every 3 seconds while `owner` (never for a guest or a reader: Slack text is the owner's
// alone), the one picked (null while a chat's tab is; the first when `first` and none is), and its messages. A picked
// tab that is `showing` is marked read; `unreadAtOpen` keeps how many of its messages were unread when it showed, until
// it stops showing, so the view can start at the first of them. A new tab, or a new mention in one, knocks. `waiting`:
// the ids of the tabs whose Claude, one of the queue's `workers`, has the sidebar's red dot; `anyWaiting`: whether any has.
export function useSlackThreads(owner: boolean, showing: boolean, first: boolean, workers: QueueItem[]) {
  const [tick, setTick] = useState(0);
  const threads = usePolled<SlackThread[]>("slack_threads", owner ? {} : null, tick).value ?? [];
  const [picked, setPicked] = useState<number | null>(null);
  const current = threads.find((t) => t.id === picked) ?? (first ? (threads[0] ?? null) : null);
  useKnock(threads.map((t) => `slack\n${t.id}\n${t.mentions}`));
  const waiting = new Set(threads.filter((t) => workers.some((w) => w.id === t.agent_item && agentWaits(w))).map((t) => t.id));
  const read = usePolled<SlackMessage[]>("slack_thread_messages", current && { id: current.id }, tick).value;
  const unread = current && showing ? current.unread : 0;
  const shownId = current && showing ? current.id : null;
  const [atOpen, setAtOpen] = useState({ id: shownId, unread });
  if (atOpen.id !== shownId) setAtOpen({ id: shownId, unread });
  useEffect(() => {
    if (current && unread > 0) invoke("read_slack_thread", { id: current.id }).then(() => setTick((t) => t + 1), () => {});
  }, [current, unread]);
  // Runs `command`, which closes the tab `id`, then reads the threads again.
  const close = async (command: string, id: number) => {
    await invoke(command, { id });
    if (id === picked) setPicked(null);
    setTick((t) => t + 1);
  };
  const end = (id: number) => close("end_slack_thread", id);
  // Stops the tab's sender from opening tabs, and ends the tab.
  const ignoreSender = (id: number) => close("ignore_slack_sender", id);
  // Runs a command that changes a thread and returns it, then reads the threads again.
  const changed = async (command: string, args: Record<string, unknown>) => {
    const thread = await invoke<SlackThread>(command, args);
    setTick((t) => t + 1);
    return thread;
  };
  // Bring in Claude and Update hand Slack text to Claude: only ever on the user's button. Bring in opens Claude's
  // conversation once it starts.
  const bringIn = async (id: number) => {
    const t = await changed("bring_claude_into_slack_thread", { id });
    if (t.agent_item !== null) openAgent(t.agent_item, t.projects[0]);
  };
  const update = (id: number) => changed("update_slack_claude", { id });
  // Reads the threads and the picked one's messages again now, as after the user's reply is sent.
  const refresh = () => setTick((t) => t + 1);
  const setProjects = (id: number, projects: string[]) => changed("set_slack_projects", { id, projects });
  return { threads, current, waiting, anyWaiting: waiting.size > 0, messages: current ? (read ?? []) : [], unreadAtOpen: atOpen.unread, pick: setPicked, end, ignoreSender, bringIn, update, setProjects, refresh };
}

export type SlackThreadsState = ReturnType<typeof useSlackThreads>;
