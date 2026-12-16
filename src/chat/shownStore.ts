import { type View } from "../util";
import { type ChatInfo } from "./types";

// What each chat last showed, by chat id: ChatShown.
const SHOWN_KEY = "chatShown";

// What the main pane showed while a chat was open: its project, the view in it, and the queue item open in it, as the
// brief (`showBrief`) or its worker. A switch back to the chat shows it again.
export type ChatShown = { project: string; view: View | null; brief: number | null; showBrief: boolean };

function readShown(): Record<string, ChatShown> {
  try {
    const all: unknown = JSON.parse(localStorage.getItem(SHOWN_KEY) ?? "{}");
    return all && typeof all === "object" ? (all as Record<string, ChatShown>) : {};
  } catch {
    return {};
  }
}
// What chat `id` last showed, if anything.
export function chatShownIn(id: number): ChatShown | null {
  const shown = readShown()[id];
  return typeof shown?.project === "string" ? shown : null;
}
// Records what chat `id` shows, dropping the records of chats no longer in `chats`.
export function rememberChatShown(id: number, shown: ChatShown, chats: ChatInfo[]) {
  const kept = Object.fromEntries(Object.entries(readShown()).filter(([k]) => chats.some((c) => String(c.id) === k)));
  try {
    localStorage.setItem(SHOWN_KEY, JSON.stringify({ ...kept, [id]: shown }));
  } catch {}
}
