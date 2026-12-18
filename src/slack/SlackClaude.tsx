import { ConversationIcon } from "../icons";
import { openAgent } from "../util";
import { type SlackMessage, type SlackThread } from "./types";
import { unseenFrom } from "./unseen";
import { SignInAgainNotice } from "./SignInAgain";

// The foot of a Slack tab, where the user hands the conversation to Claude: Bring in Claude starts it, once the triager
// has found a project for it to work in; after that, Update with unseen messages gives it the ones under the unseen
// line (greyed out while there are none), and Open Claude shows its conversation. Above them, a notice while the Slack
// sign-in needs renewing before Send to Slack can post.
export function SlackClaude({ thread, messages, busy, onBringIn, onUpdate }: { thread: SlackThread; messages: SlackMessage[]; busy: boolean; onBringIn: () => void; onUpdate: () => void }) {
  if (thread.agent_item === null) {
    const ready = thread.triaged && thread.projects.length > 0;
    return (
      <>
        <SignInAgainNotice />
        <div className="chat-send slack-claude">
          <button disabled={busy || !ready} onClick={onBringIn}>
            Bring in Claude
          </button>
          {!ready && <span className="muted">{thread.triaged ? "No project matches it, so Claude has nowhere to work." : "Waiting for its projects…"}</span>}
        </div>
      </>
    );
  }
  const unseen = messages.length - unseenFrom(messages, thread.seen_ts);
  const item = thread.agent_item;
  return (
    <>
      <SignInAgainNotice />
      <div className="chat-send slack-claude">
        <button disabled={busy || unseen === 0} onClick={onUpdate}>
          Update with unseen messages{unseen > 0 && ` (${unseen})`}
        </button>
        <button onClick={() => openAgent(item, thread.projects[0])}>
          <ConversationIcon /> Open Claude
        </button>
      </div>
    </>
  );
}
