import { useEffect, useState } from "react";
import { type SlackStatus } from "../settings/SlackSettings";
import { invoke } from "../transport";
import { type SlackMessage, type SlackThread } from "./types";

// The ts of the first message of `messages` after `readTs` that is not from the user `me`; null when there is none, or
// no `readTs`. Slack's ts sort as text.
export function firstUnread(messages: SlackMessage[], readTs: string | null, me: string | null) {
  if (readTs === null) return null;
  return messages.find((m) => m.ts > readTs && m.user !== me)?.ts ?? null;
}

// The signed-in Slack user's id, read once while `owner`; undefined until read, null when signed out or unread.
function useSlackUser(owner: boolean) {
  const [me, setMe] = useState<string | null | undefined>(undefined);
  useEffect(() => {
    if (owner) invoke<SlackStatus | null>("slack_status").then((s) => setMe(s?.workspace?.user_id ?? null), () => setMe(null));
  }, [owner]);
  return me;
}

// The first unread message of the tab `shown`, as it was when the tab showed: its read position then, kept before
// marking it read moves it, and the first of its `messages` read for it (`fresh`) after that position. A message that
// comes in later moves nothing. Undefined until its messages and the user are read; null with nothing unread, or no
// Slack marker.
export function useFirstUnreadAtOpen(owner: boolean, shown: SlackThread | null, messages: SlackMessage[] | null, fresh: boolean) {
  const me = useSlackUser(owner);
  const opened = takeReadPosition(shown);
  const [atOpen, setAtOpen] = useState(opened);
  const found = addFirstUnread(atOpen, messages, fresh, me);
  if (atOpen.id !== opened.id) setAtOpen(opened);
  else if (found) setAtOpen(found);
  return atOpen.id === opened.id ? atOpen.ts : undefined;
}

// A tab as it showed: its id and read position, and once found, the ts of its first unread message.
type AtOpen = { id: number | null; readTs: string | null; ts?: string | null };

// The id and read position of the tab `shown` as it shows.
const takeReadPosition = (shown: SlackThread | null): AtOpen => ({ id: shown?.id ?? null, readTs: shown?.read_ts ?? null });

// `atOpen` with its first unread message found in `messages`, once they are read for it (`fresh`) and the user `me` is
// read; null before then, and once found.
function addFirstUnread(atOpen: AtOpen, messages: SlackMessage[] | null, fresh: boolean, me: string | null | undefined): AtOpen | null {
  if (atOpen.id === null || atOpen.ts !== undefined || !messages || !fresh || me === undefined) return null;
  return { ...atOpen, ts: firstUnread(messages, atOpen.readTs, me) };
}
