import { useEffect } from "react";
import { leaveEndedChat, setOpenChat, useFollowSession } from "./session";

// Joins the follow session of the chat open in this window (`chat`, null when none shows). `chats`: the ids of every
// chat this person is in.
export function useOpenChat(chat: number | null, chats: number[]) {
  useEffect(() => setOpenChat(chat), [chat]);
  useEffect(() => () => setOpenChat(null), []);
  const joined = useFollowSession((s) => s.chat);
  const ended = joined !== null && !chats.includes(joined);
  useEffect(() => {
    if (ended) leaveEndedChat();
  }, [ended]);
}
