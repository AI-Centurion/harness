import { useEffect, useState } from "react";
import { usePolled } from "../chat/useChats";
import { useKnock } from "../app/useChimes";
import { invoke } from "../transport";
import { agentWaits } from "../queue/AgentDot";
import { openAgent, type QueueItem } from "../util";
import { type SlackMessage, type SlackThread } from "./types";
import { useFinishedClaudes } from "./useFinishedClaudes";
import { useFirstUnreadAtOpen } from "./useFirstUnreadAtOpen";

// The open Slack tabs, read every 3 seconds while `owner` (never for a guest or a reader: Slack text is the owner's
// alone), the one picked (null while a chat's tab is; the first when `first` and none is), and its messages. A picked
// tab that is `showing` is marked read; `firstUnreadTs` is the first of its messages that was unread when it showed, kept
// until it stops showing, so the view can start there. A new tab, or a new mention in one, knocks. Of the tabs with a
// Claude, one of the queue's `workers`: `asking`, the ids of those whose Claude has the sidebar's red dot; `finished`,
// those whose Claude stopped working since the tab was last open; `waiting`, those, and those with unread messages;
// `anyWaiting`: whether any is.
export function useSlackThreads(owner: boolean, showing: boolean, first: boolean, workers: QueueItem[]) {
  const [tick, setTick] = useState(0);
  const polledThreads = usePolled<SlackThread[]>("slack_threads", owner ? {} : null, tick).value;
  const threads = polledThreads ?? [];
  const threadsLoaded = Array.isArray(polledThreads);
  const [picked, setPicked] = useState<number | null>(null);
  const current = findPickedTab(threads, picked, first);
  useKnock(threads.map((t) => `slack\n${t.id}\n${t.mentions}`));
  const asking = findAskingTabs(threads, workers);
  const finished = useFinishedClaudes(threadsLoaded ? threads : null, workers, showing ? (current?.id ?? null) : null);
  const waiting = findWaitingTabs(threads, asking, finished);
  // Reads the threads and the picked one's messages again now, as after the user's reply is sent.
  const refresh = () => setTick((t) => t + 1);
  const { messages, firstUnreadTs } = useTabMessages(owner, showing, current, tick, refresh);
  // Runs `command`, which closes the tab `id`, then reads the threads again.
  const close = async (command: string, id: number) => {
    await invoke(command, { id });
    if (id === picked) setPicked(null);
    setTick((t) => t + 1);
  };
  const end = (id: number) => close("end_slack_thread", id);
  // Stops the tab's sender from opening tabs, and ends the tab.
  const muteSender = (id: number) => close("mute_slack_sender", id);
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
  const setProjects = (id: number, projects: string[]) => changed("set_slack_projects", { id, projects });
  return { threads, current, asking, finished, waiting, anyWaiting: waiting.size > 0, messages, firstUnreadTs, pick: setPicked, end, muteSender, bringIn, update, setProjects, refresh };
}

// The tab `picked`; while none is, the first when `first`, else null.
function findPickedTab(threads: SlackThread[], picked: number | null, first: boolean) {
  return threads.find((t) => t.id === picked) ?? (first ? (threads[0] ?? null) : null);
}

// The ids of the tabs whose Claude, one of the queue's `workers`, has the sidebar's red dot: it asks or is blocked.
function findAskingTabs(threads: SlackThread[], workers: QueueItem[]) {
  return new Set(threads.filter((t) => workers.some((w) => w.id === t.agent_item && agentWaits(w))).map((t) => t.id));
}

// The ids of the tabs that need the user: those whose Claude asks (`asking`) or finished (`finished`), and those with a
// Claude and unread messages.
function findWaitingTabs(threads: SlackThread[], asking: Set<number>, finished: Set<number>) {
  return new Set(threads.filter((t) => asking.has(t.id) || finished.has(t.id) || (t.agent_item !== null && t.unread > 0)).map((t) => t.id));
}

// The messages of the tab `current`, read on each new `tick`, and the first of them unread when it showed. Shown, it is
// marked read, then `refresh` reads the tabs again.
function useTabMessages(owner: boolean, showing: boolean, current: SlackThread | null, tick: number, refresh: () => void) {
  const polled = usePolled<SlackMessage[]>("slack_thread_messages", current && { id: current.id }, tick);
  const unread = current && showing ? current.unread : 0;
  const firstUnreadTs = useFirstUnreadAtOpen(owner, showing ? current : null, polled.value, polled.fresh);
  useEffect(() => {
    if (current && unread > 0) invoke("read_slack_thread", { id: current.id }).then(refresh, () => {});
  }, [current, unread]);
  return { messages: current ? (polled.value ?? []) : [], firstUnreadTs };
}

export type SlackThreadsState = ReturnType<typeof useSlackThreads>;
