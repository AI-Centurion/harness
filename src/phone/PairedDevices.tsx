import { useState } from "react";
import { invoke } from "../transport";
import { day, useDevices } from "../sharing";
import { ACCESS_TEXT } from "../dialogs/DeviceList";
import { SettingsRows } from "../settings/window/SettingsCard";
import { SettingsRow } from "../settings/window/SettingsRow";

// The browsers paired with this Mac, each with Deauthorize.
export function PairedDevices() {
  const { devices, reload } = useDevices(true);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const remove = (key: string) => {
    setBusy(true);
    invoke("remove_device", { key })
      .then(() => setError(null), (e) => setError(String(e)))
      .finally(() => (setBusy(false), reload()));
  };
  return (
    <SettingsRows title="Paired devices">
      {devices.map((d) => (
        <SettingsRow key={d.key} icon="phone" name={d.name} note={`Added ${day(d.added_at)} · ${ACCESS_TEXT[d.access]}`}>
          <button type="button" className="close" disabled={busy} aria-label={`Deauthorize ${d.name}`} onClick={() => remove(d.key)}>
            Deauthorize
          </button>
        </SettingsRow>
      ))}
      {!devices.length && <SettingsRow icon="phone" name={<span className="muted">None yet</span>} />}
      {error && <p className="error">{error}</p>}
    </SettingsRows>
  );
}
