import { type SlackMessage, type SlackThread } from "./types";

// The name of the sender the tab's Ignore button ignores, as the back end picks it (slack/ignore.rs): in a direct
// message with one app or person (a channel ID starting with D), whom it is with; elsewhere, the sender of the first
// message that calls on the user. Null when there is none, or Slack gave no name for them.
export function senderToIgnore(thread: SlackThread, messages: SlackMessage[]): string | null {
  if (thread.direct && thread.channel.startsWith("D")) return thread.channel_name;
  return messages.find((m) => m.mention && m.user !== "")?.name || null;
}
