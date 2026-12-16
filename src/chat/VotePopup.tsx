import { useEffect, useState } from "react";
import { useMe } from "../sharing";
import { type Chat } from "./types";
import { VOTE_EVENT } from "./voteEvent";
import { VoteDialog } from "./VoteDialog";

// Asks this window's person to vote, one open vote at a time, in each of the open tab's chat's votes they have not voted in. Not now, or Escape, puts
// a vote aside until its line's Vote button is pressed (VOTE_EVENT).
export function VotePopup({ chat, reload }: { chat: Chat | null; reload: () => void }) {
  const me = useMe();
  const [aside, setAside] = useState<number[]>([]);
  useEffect(() => {
    const show = (e: Event) => setAside((ids) => ids.filter((id) => id !== (e as CustomEvent<number>).detail));
    addEventListener(VOTE_EVENT, show);
    return () => removeEventListener(VOTE_EVENT, show);
  }, []);
  const vote = chat?.votes.find((v) => !v.voted.includes(me.login) && !aside.includes(v.id));
  return chat && vote ? <VoteDialog key={vote.id} chat={chat.chat.id} vote={vote} onVoted={reload} onClose={() => setAside((ids) => [...ids, vote.id])} /> : null;
}
