import { ClaudeButtons } from "../chat/ClaudeButtons";
import { SlackReply } from "./SlackReply";
import { type SlackMessage, type SlackThread } from "./types";
import { unseenFrom } from "./unseen";
import { SignInAgainNotice } from "./SignInAgain";

// The foot of a Slack tab: a notice while the Slack sign-in needs renewing, the reply box, and the buttons that hand the
// conversation to Claude, once the triager has found a project for it to work in.
export function SlackClaude({ thread, messages, busy, onBringIn, onUpdate, onSent }: { thread: SlackThread; messages: SlackMessage[]; busy: boolean; onBringIn: () => void; onUpdate: () => void; onSent?: () => void }) {
  const notReady = !thread.triaged ? "Waiting for its projects…" : !thread.projects.length ? "No project matches it, so Claude has nowhere to work." : undefined;
  return (
    <>
      <SignInAgainNotice />
      <SlackReply thread={thread} onSent={onSent} />
      <ClaudeButtons conversation={thread} unseen={messages.length - unseenFrom(messages, thread.seen_ts)} notReady={notReady} busy={busy} onBringIn={onBringIn} onUpdate={onUpdate} />
    </>
  );
}
