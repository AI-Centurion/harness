import { type View } from "../util";
// What each Collaborate tab last showed, by its TabKey: ChatShown.
const SHOWN_KEY = "chatShown";

// A Collaborate tab: a chat's id, or a Slack conversation's id after "slack:" or a WhatsApp or text conversation's after
// "inbox:", since the three count separately.
export type TabKey = number | `slack:${number}` | `inbox:${number}`;
export const slackTabKey = (id: number): TabKey => `slack:${id}`;
export const inboxTabKey = (id: number): TabKey => `inbox:${id}`;
export const tabKind = (key: TabKey | string) => (String(key).startsWith("slack:") ? "slack" : String(key).startsWith("inbox:") ? "inbox" : "chat");

// What the main pane showed while a tab was open: its project, the view in it, and the queue item open in it, as the
// brief (`showBrief`) or its worker; and whether the project was folded in the sidebar, which older records lack. A
// switch back to the tab shows it again.
export type ChatShown = { project: string; view: View | null; brief: number | null; showBrief: boolean; folded?: boolean };

function readShown(): Record<string, ChatShown> {
  try {
    const all: unknown = JSON.parse(localStorage.getItem(SHOWN_KEY) ?? "{}");
    return all && typeof all === "object" ? (all as Record<string, ChatShown>) : {};
  } catch {
    return {};
  }
}
// What tab `key` last showed, if anything.
export function chatShownIn(key: TabKey): ChatShown | null {
  const shown = readShown()[key];
  return typeof shown?.project === "string" ? shown : null;
}
// Records what tab `key` shows, dropping the records of the tabs of its kind that are not in `openTabsOfKind`, the open ones.
// The other kinds' stay: their tabs may not have been read yet.
export function rememberChatShown(key: TabKey, shown: ChatShown, openTabsOfKind: { id: TabKey }[]) {
  const kept = Object.entries(readShown()).filter(([k]) => tabKind(k) !== tabKind(key) || openTabsOfKind.some((t) => String(t.id) === k));
  try {
    localStorage.setItem(SHOWN_KEY, JSON.stringify({ ...Object.fromEntries(kept), [key]: shown }));
  } catch {}
}
