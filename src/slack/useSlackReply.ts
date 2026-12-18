import { useEffect, useState } from "react";
import { invoke } from "../transport";
import { conversationName } from "./channelName";
import { type SlackReply } from "./SendToSlack";
import { type SlackThread } from "./types";

// Where Send to Slack posts from the conversation of queue item `itemId`: the Slack thread the user brought Claude in
// as that conversation, or null for any other conversation. Only for `owner`: Slack is the owner's alone.
export function useSlackReply(itemId: number | undefined, owner: boolean): SlackReply | null {
  const [reply, setReply] = useState<SlackReply | null>(null);
  useEffect(() => {
    setReply(null);
    if (itemId === undefined || !owner) return;
    let live = true;
    invoke<SlackThread[]>("slack_threads")
      .then((threads) => {
        const t = threads.find((t) => t.agent_item === itemId);
        if (live && t) setReply({ conversationId: itemId, where: t.reply_to === "channel" ? conversationName(t) : `the thread in ${conversationName(t)}` });
      })
      .catch(() => {});
    return () => void (live = false);
  }, [itemId, owner]);
  return reply;
}
