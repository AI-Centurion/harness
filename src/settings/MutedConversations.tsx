import { useState } from "react";
import { usePolled } from "../chat/useChats";
import type { Conversation } from "../inbox/types";
import { invoke } from "../transport";
import { SettingsRows } from "./window/SettingsCard";
import { SettingsRow } from "./window/SettingsRow";

// A messaging service's muted conversations, each with a button to unmute it.
export function MutedConversations({ service }: { service: string }) {
  const [tick, setTick] = useState({});
  const muted = (usePolled<Conversation[]>("inbox_conversations", {}, tick).value || []).filter((c) => c.muted && c.service === service);
  const unmute = (conversation: number) => invoke("mute_inbox_conversation", { conversation, muted: false }).finally(() => setTick({}));
  if (muted.length === 0) return null;
  return (
    <SettingsRows title="Muted conversations">
      {muted.map((c) => (
        <SettingsRow key={c.id} name={c.name} note="New messages open no tab">
          <button className="close" onClick={() => unmute(c.id)}>
            Unmute
          </button>
        </SettingsRow>
      ))}
    </SettingsRows>
  );
}
