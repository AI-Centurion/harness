import { SettingsRows } from "../settings/window/SettingsCard";
import { SettingsRow } from "../settings/window/SettingsRow";
import { day } from "../sharing";
import { invoke } from "../transport";
import { type PushPhone, type RemoteStatus, type RunRemote } from "./remote";

// The phones getting notifications from this Mac, each with Remove.
export function NotifiedPhones({ phones, run }: { phones: PushPhone[]; run: RunRemote }) {
  const remove = (id: number) => run(invoke("remove_push_phone", { id }).then(() => invoke<RemoteStatus>("remote_access")));
  return (
    <SettingsRows title="Phones getting notifications">
      {phones.map((p) => (
        <SettingsRow key={p.id} icon="bell" name={p.label} note={`Added ${day(p.added_at)}`}>
          <button type="button" className="close" aria-label={`Remove ${p.label}`} onClick={() => void remove(p.id)}>
            Remove
          </button>
        </SettingsRow>
      ))}
      {!phones.length && (
        <SettingsRow
          icon="bell"
          name={<span className="muted">None yet</span>}
          note="On the phone, in Harness: Settings, General, then switch on Notifications."
        />
      )}
    </SettingsRows>
  );
}
