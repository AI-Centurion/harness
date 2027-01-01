import { useEffect, useState } from "react";
import { usePolled } from "../chat/useChats";
import { useKnock } from "../app/useChimes";
import { invoke } from "../transport";
import type { Conversation, Message } from "./types";

// The conversations from the messaging services, read every 3 seconds while `owner` (never for a guest or a reader: the messages are the
// owner's alone): `conversations`, all of them; `tabs`, those with an open tab; `current`, the one `picked` (the first
// when `first` and none is), with its `messages`. A picked tab that is `showing` is marked read, here and in its service,
// while the window has focus. `onPicked` changes the pick, which the caller keeps so that one tab is picked across
// chats, Slack, comments and messaging services.
export function useInbox(owner: boolean, showing: boolean, picked: number | null, first: boolean, onPicked: (id: number | null) => void) {
  const [tick, setTick] = useState({});
  const refresh = () => setTick({});
  const conversations = usePolled<Conversation[]>("inbox_conversations", owner ? {} : null, tick).value || [];
  const tabs = conversations.filter((c) => c.tab_opened_at !== null).sort((a, b) => a.tab_opened_at! - b.tab_opened_at!);
  const current = tabs.find((c) => c.id === picked) || (first ? tabs[0] || null : null);
  const messages = usePolled<Message[]>("inbox_messages", current && { conversation: current.id }, tick);
  useKnock(tabs.filter((c) => c.unread > 0).map((c) => `inbox\n${c.id}\n${c.last_at}`));

  const shownUnread = showing && current ? current.unread : 0;
  useEffect(() => {
    if (!shownUnread) return;
    const read = () => document.hasFocus() && invoke("read_inbox_conversation", { conversation: current!.id }).then(refresh, () => {});
    read();
    window.addEventListener("focus", read);
    return () => window.removeEventListener("focus", read);
  }, [current?.id, shownUnread]);

  const change = async (command: string, args: Record<string, unknown>) => {
    await invoke(command, args);
    refresh();
  };
  // Closes the tab until a new message opens it again.
  const end = async (id: number) => {
    await change("end_inbox_conversation", { conversation: id });
    if (id === picked) onPicked(null);
  };
  // Closes the tab, and no new message opens it again until it is unmuted in Settings.
  const mute = async (id: number) => {
    await change("mute_inbox_conversation", { conversation: id, muted: true });
    if (id === picked) onPicked(null);
  };
  const open = async (id: number) => {
    await change("open_inbox_conversation", { conversation: id });
    onPicked(id);
  };
  return { conversations, tabs, current, messages: messages.fresh ? messages.value || [] : [], end, mute, open, refresh };
}
