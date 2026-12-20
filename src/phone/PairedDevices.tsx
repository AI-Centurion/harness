import { useState } from "react";
import { invoke } from "../transport";
import { useDevices } from "../sharing";
import { DeviceList } from "../dialogs/DeviceList";

// The browsers paired with this Mac, each with Remove.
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
    <>
      <h3>Paired devices</h3>
      {devices.length ? (
        <ul className="list">
          <DeviceList devices={devices} busy={busy} onRemove={remove} />
        </ul>
      ) : (
        <p className="muted">None yet.</p>
      )}
      {error && <p className="error">{error}</p>}
    </>
  );
}
