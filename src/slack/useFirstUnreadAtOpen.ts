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
  const id = shown?.id ?? null;
  const [atOpen, setAtOpen] = useState<{ id: number | null; readTs: string | null; ts?: string | null }>({ id, readTs: shown?.read_ts ?? null });
  if (atOpen.id !== id) setAtOpen({ id, readTs: shown?.read_ts ?? null });
  else if (id !== null && atOpen.ts === undefined && messages && fresh && me !== undefined) setAtOpen({ ...atOpen, ts: firstUnread(messages, atOpen.readTs, me) });
  return atOpen.id === id ? atOpen.ts : undefined;
}
