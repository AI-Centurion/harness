import { invoke } from "../transport";
import { SettingsRows } from "./window/SettingsCard";
import { SettingsRow } from "./window/SettingsRow";

// A Slack app or person whose messages open no tab (slack/muted_senders.rs).
export type MutedSender = { user_id: string; name: string };

// The signed-in workspace's muted senders, each with Unmute; nothing while there are none. `run` runs a call
// that answers the senders still muted, and shows its error.
export function SlackMutedSenders({ senders, run }: { senders: MutedSender[]; run: (call: () => Promise<MutedSender[]>) => void }) {
  if (senders.length === 0) return null;
  const unmute = (userId: string) => run(() => invoke<MutedSender[]>("unmute_slack_sender", { userId }));
  return (
    <SettingsRows title="Muted senders">
      {senders.map((s) => (
        <SettingsRow key={s.user_id} name={s.name} note="Their messages open no tab">
          <button className="close" onClick={() => unmute(s.user_id)}>
            Unmute
          </button>
        </SettingsRow>
      ))}
    </SettingsRows>
  );
}
