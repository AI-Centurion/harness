import { useEffect, useState } from "react";
import { isReadOnly, type Whoami } from "../sharing";
import { invoke, poll } from "../transport";
import { type Chat, CHAT_POLL_MS, type ChatInfo, type ChatList, NO_CHATS } from "./types";

// The chat tab last picked.
const TAB_KEY = "chatTab";
// `cmd`'s answer, read at once, every 3 seconds and on each new `tick`; null while `args` is null. A failed read keeps
// the last answer, as does a change of `args` until the first read for them: `fresh` says whether `value` was read for
// the current `args`. `set` changes it until the next read.
export function usePolled<T>(cmd: string, args: Record<string, unknown> | null, tick: unknown) {
  const [value, setValue] = useState<T | null>(null);
  const [valueKey, setValueKey] = useState<string | null>(null);
  const key = args && JSON.stringify(args);
  useEffect(() => {
    if (key === null) return;
    let live = true;
    const load = () => poll<T>(cmd, JSON.parse(key)).then((v) => live && (setValue(v), setValueKey(key)), () => {});
    load();
    const timer = setInterval(load, CHAT_POLL_MS);
    return () => {
      live = false;
      clearInterval(timer);
    };
  }, [cmd, key, tick]);
  return { value: key === null ? null : value, fresh: key !== null && key === valueKey, set: setValue };
}

// The chats, the one whose tab is picked (else the first), and its messages. `rename` renames a chat and shows its new
// name at once; it resolves to null, or the error to show.
export function useChats() {
  const [tick, setTick] = useState(0);
  const polled = usePolled<ChatList>("list_chats", {}, tick);
  const list = polled.value ?? NO_CHATS;
  const [picked, setPicked] = useState(() => Number(localStorage.getItem(TAB_KEY)) || 0);
  const current = list.chats.find((c) => c.id === picked) ?? list.chats.at(0) ?? null;
  const read = usePolled<Chat>("chat_messages", current && { chat: current.id }, tick).value;
  const pick = (id: number) => {
    localStorage.setItem(TAB_KEY, String(id));
    setPicked(id);
  };
  async function rename(id: number, title: string) {
    try {
      const renamed = await invoke<ChatInfo>("rename_chat", { chat: id, title });
      polled.set((l) => l && { ...l, chats: l.chats.map((c) => (c.id === id ? renamed : c)) });
      return null;
    } catch (e) {
      return String(e);
    }
  }
  // A read of another tab's chat, still showing just after a switch, is not this one's.
  const chat = read?.chat.id === current?.id ? read : null;
  return { list, current, chat, pick, rename, reload: () => setTick((t) => t + 1) };
}

// A guest always has the chats; the owner has them unless they switched sharing off in Settings.
export const chatShown = (me: Whoami, list: ChatList) => isReadOnly(me) || list.sharing;
