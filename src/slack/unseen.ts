import { type SlackMessage } from "./types";

// The index of the first message Claude has not been given: the first after `seenTs`, every one when it has none. Slack's
// ts sort as text.
export function unseenFrom(messages: SlackMessage[], seenTs: string | null) {
  if (seenTs === null) return 0;
  const i = messages.findIndex((m) => m.ts > seenTs);
  return i < 0 ? messages.length : i;
}
