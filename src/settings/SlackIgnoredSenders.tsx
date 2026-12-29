import { invoke } from "../transport";
import { SettingsRows } from "./window/SettingsCard";
import { SettingsRow } from "./window/SettingsRow";

// A Slack app or person whose messages open no tab (slack/ignored_senders.rs).
export type IgnoredSender = { user_id: string; name: string };

// The signed-in workspace's ignored senders, each with Stop ignoring; nothing while there are none. `run` runs a call
// that answers the senders still ignored, and shows its error.
export function SlackIgnoredSenders({ senders, run }: { senders: IgnoredSender[]; run: (call: () => Promise<IgnoredSender[]>) => void }) {
  if (senders.length === 0) return null;
  const stop = (userId: string) => run(() => invoke<IgnoredSender[]>("stop_ignoring_slack_sender", { userId }));
  return (
    <SettingsRows title="Ignored senders">
      {senders.map((s) => (
        <SettingsRow key={s.user_id} name={s.name} note="Their messages open no tab">
          <button className="close" onClick={() => stop(s.user_id)}>
            Stop ignoring
          </button>
        </SettingsRow>
      ))}
    </SettingsRows>
  );
}
