import { useEffect, useState } from "react";
import { type Whoami } from "../sharing";
import { type ChatInfo } from "./types";

const SEEN_KEY = "chatSeen";
const seenKey = (id: number) => `${SEEN_KEY}:${id}`;

// The lines others posted in each chat since it was last open, by chat id. `openId`: the chat shown now, whose lines
// are seen as they come, so it has none. `seenAtOpen`: the id of the last line seen in it before it showed, kept until
// it stops showing, so the view can start at the first line after it.
export function useChatUnread(chats: ChatInfo[], me: Whoami, openId: number | null) {
  const [seen, setSeen] = useState<Record<number, number>>({});
  const seenIn = (id: number) => seen[id] ?? (Number(localStorage.getItem(seenKey(id))) || 0);
  const [atOpen, setAtOpen] = useState({ id: openId, seen: openId === null ? 0 : seenIn(openId) });
  if (atOpen.id !== openId) setAtOpen({ id: openId, seen: openId === null ? 0 : seenIn(openId) });
  const open = chats.find((c) => c.id === openId);
  const last = open?.recent.at(-1)?.id ?? 0;
  const openSeen = open ? seenIn(open.id) : 0;
  useEffect(() => {
    if (!open || last <= openSeen) return;
    localStorage.setItem(seenKey(open.id), String(last));
    setSeen((s) => ({ ...s, [open.id]: last }));
  }, [open?.id, last, openSeen]);
  const byChat: Record<number, number> = {};
  for (const c of chats) byChat[c.id] = c.id === openId ? 0 : c.recent.filter((m) => m.id > seenIn(c.id) && m.author !== me.login).length;
  return { byChat, seenAtOpen: atOpen.seen };
}
