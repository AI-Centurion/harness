import { useState } from "react";
import { usePoll } from "../about/usePoll";
import { type RulesUpdate } from "../settings/types";
import { invoke } from "../transport";

// The sidebar's line after Harness merged new default Rules for agents into the user's rules (rules.rs), until it is
// clicked: the click marks the update seen and opens it in Settings.
export function RulesUpdateNotice({ onOpen }: { onOpen: () => void }) {
  const [update, setUpdate] = useState<RulesUpdate | null>(null);
  usePoll<RulesUpdate | null>("rules_last_update", 3000, setUpdate, () => {});
  if (!update || update.seen) return null;
  function open() {
    setUpdate((u) => u && { ...u, seen: true });
    void invoke("mark_rules_update_seen").catch(() => {});
    onOpen();
  }
  return (
    <button className="rules-update-notice" onClick={open}>
      Rules for agents updated
    </button>
  );
}
