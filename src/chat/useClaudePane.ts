import { useEffect } from "react";
import { openAgent } from "../util";
import { type ConversationWithClaude } from "./conversationClaude";

// Shows the picked Slack, WhatsApp or text conversation's Claude in the main pane, when it has one: whenever the
// conversation is picked or Collaborate opens on it (`showing`), and each time the returned function runs, which
// Collaborate calls on a click or focus anywhere inside it.
export function useClaudePane(conversation: ConversationWithClaude | null, showing: boolean) {
  const item = conversation?.agent_item ?? null;
  const project = conversation?.projects[0];
  const open = () => {
    if (item !== null) openAgent(item, project);
  };
  useEffect(() => {
    if (showing) open();
    // `open` reads only these.
  }, [showing, item, project]);
  return open;
}
