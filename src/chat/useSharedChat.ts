import { useState } from "react";
import { type Whoami } from "../sharing";
import { chatShown, useChats } from "./useChats";
import { useFollowView } from "./followView";
import { useChatUnread } from "./useChatUnread";
import { useChatOpen } from "./useChatOpen";

// Where a link in the chat leads: `queue` for an item, `pane` for a project opened from the chat's context.
export type ChatLeave = "queue" | "pane";

// The chats' state for App: the chats, the open tab's chat, whether they show, the drawer, the unread counts (per chat
// in `unreadBy`, and their total in `unread`), the Back to chat button that a link followed out of the drawer leaves,
// `showing`: the chat is open and not minimised, and `focus`: the open tab's chat while it shows, whose projects alone
// the sidebar lists; never an All chat, which has every project. `embedded`: the chat shows under the queue.
export function useSharedChat(me: Whoami, embedded: boolean, openQueue: () => void, closeQueue: () => void) {
  const chats = useChats();
  const fold = useChatOpen();
  const [open, setOpen] = useState(false);
  const [back, setBack] = useState(false);
  const on = chatShown(me, chats.list);
  const showing = embedded ? fold.open : open;
  const { byChat: unreadBy, total: unread } = useChatUnread(chats.list.chats, me, showing ? (chats.current?.id ?? null) : null);
  useFollowView(on ? chats.current : null);
  const leave = (to: ChatLeave) => {
    setOpen(false);
    setBack(true);
    if (to === "queue") openQueue();
  };
  const reopen = () => {
    setBack(false);
    closeQueue();
    setOpen(true);
  };
  const focus = on && showing && !chats.current?.all ? chats.current : null;
  return { ...chats, fold, on, showing, open, setOpen, back, unread, unreadBy, leave, reopen, focus };
}

export type SharedChatState = ReturnType<typeof useSharedChat>;
