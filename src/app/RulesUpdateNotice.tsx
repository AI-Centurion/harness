import { useState } from "react";
import { usePoll } from "../about/usePoll";

// The sidebar's line while a new default of the Rules for agents waits for the user's choice (rules.rs); a click opens
// the conversation about it. It goes once a choice is saved, by the next answer.
export function RulesUpdateNotice({ onOpen }: { onOpen: () => void }) {
  const [pending, setPending] = useState(false);
  usePoll<boolean>("rules_update_pending", 3000, setPending, () => {});
  if (!pending) return null;
  return (
    <button className="rules-update-notice" title="Harness has new default Rules for agents. Choose in the conversation whether to use them, keep yours, or go through the changes." onClick={onOpen}>
      New default rules for agents: choose
    </button>
  );
}
