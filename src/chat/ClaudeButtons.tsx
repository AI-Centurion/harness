import { ConversationIcon } from "../icons";
import { openAgent } from "../util";
import { type ConversationWithClaude } from "./conversationClaude";

// The buttons that hand a Slack, WhatsApp or text conversation to Claude. Bring in Claude starts it, unless `notReady`
// says why it cannot yet; after that, Update with unseen messages gives it the `unseen` ones (greyed out while there are
// none), and Open Claude shows its conversation.
export function ClaudeButtons(props: { conversation: ConversationWithClaude; unseen: number; notReady?: string; busy: boolean; onBringIn: () => void; onUpdate: () => void }) {
  const { conversation, unseen, notReady, busy, onBringIn, onUpdate } = props;
  const item = conversation.agent_item;
  if (item === null)
    return (
      <div className="claude-buttons">
        <button disabled={busy || !!notReady} onClick={onBringIn}>
          Bring in Claude
        </button>
        {notReady && <span className="muted">{notReady}</span>}
      </div>
    );
  return (
    <div className="claude-buttons">
      <button disabled={busy || unseen === 0} onClick={onUpdate}>
        Update with unseen messages{unseen > 0 && ` (${unseen})`}
      </button>
      <button onClick={() => openAgent(item, conversation.projects[0])}>
        <ConversationIcon /> Open Claude
      </button>
    </div>
  );
}
