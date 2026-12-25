import { useEffect, useRef } from "react";
import { type ChatInfo, type ChatView } from "./types";
import { isFollowing } from "../follow/session";

// Each new view `chat`'s Claude shows, sent to App (useNotificationTargets) once: not the one it had when first read.
export const CHAT_VIEW_EVENT = "harness-chat-view";
export const followView = (view: ChatView) => dispatchEvent(new CustomEvent(CHAT_VIEW_EVENT, { detail: view }));

export function useFollowView(chat: ChatInfo | null) {
  const seen = useRef(new Map<number, number>());
  useEffect(() => {
    if (!chat) return;
    const last = seen.current.get(chat.id);
    seen.current.set(chat.id, chat.view_seq);
    if (last !== undefined && chat.view_seq > last && chat.view && !isFollowing()) followView(chat.view);
  }, [chat?.id, chat?.view_seq]);
}
