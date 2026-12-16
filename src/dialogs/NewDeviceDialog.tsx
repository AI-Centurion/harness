import { useEffect, useRef, useState } from "react";
import { invoke } from "../transport";
import { type DeviceRequest, type Devices, type Whoami } from "../sharing";

// "iOS · signed in to Tailscale as will@x.com · 100.88.14.2"
const deviceDetail = (r: DeviceRequest) => [r.device.os, `signed in to Tailscale as ${r.device.login}`, r.ip].filter(Boolean).join(" · ");

const day = (at: string) => new Date(at.replace(" ", "T") + "Z").toLocaleDateString(undefined, { day: "numeric", month: "short" });

// Asks the owner whether a device signed in as them, but not paired with the token, may read Harness. Lists their
// devices that already have access, each with Remove.
export function NewDeviceDialog({
  request,
  devices,
  me,
  onDone,
  onClose,
}: {
  request: DeviceRequest;
  devices: Devices;
  me: Whoami;
  onDone: () => void;
  onClose: () => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => dialog.current?.showModal(), []);

  async function run(command: string, args: Record<string, unknown>, close: boolean) {
    setBusy(true);
    try {
      await invoke(command, args);
      setError(null);
      onDone();
      if (close) dialog.current?.close();
    } catch (e) {
      setError(String(e));
    }
    setBusy(false);
  }
  const answer = (access: "read" | "refused") => run("decide_device", { id: request.device.id, access }, true);
  const remove = (id: string) => run("remove_device", { id }, false);

  const reading = devices.requests.filter((r) => r.access === "read");
  return (
    <dialog ref={dialog} className="connect new-device" aria-labelledby="new-device-title" onClose={onClose} onCancel={(e) => busy && e.preventDefault()}>
      <h2 id="new-device-title">A new device wants read access</h2>
      <div className="device-box">
        <strong>{request.device.name}</strong>
        <span className="muted">{deviceDetail(request)}</span>
      </div>
      <p>
        Read access lets this device see all of Harness and join the chat. It can't message Claude, change the queue or
        type in terminals. Full access is only for devices paired at this Mac with Pair phone.
      </p>
      <h3>Your devices</h3>
      <ul className="list">
        <li className="settings-row person">
          <span>
            <span>This Mac</span>
            <span className="muted">{[me.mac, "full access"].filter(Boolean).join(" · ")}</span>
          </span>
        </li>
        {devices.paired.map((p) => (
          <li key={p.device.id} className="settings-row person">
            <span>
              <span>{p.device.name}</span>
              <span className="muted">paired {day(p.paired_at)} · full access</span>
            </span>
            <button type="button" className="close" disabled={busy} aria-label={`Remove ${p.device.name}`} onClick={() => remove(p.device.id)}>
              Remove
            </button>
          </li>
        ))}
        {reading.map((r) => (
          <li key={r.device.id} className="settings-row person">
            <span>
              <span>{r.device.name}</span>
              <span className="muted">allowed {day(r.asked_at)} · read access</span>
            </span>
            <button type="button" className="close" disabled={busy} aria-label={`Remove ${r.device.name}`} onClick={() => remove(r.device.id)}>
              Remove
            </button>
          </li>
        ))}
      </ul>
      {error && <p className="error">{error}</p>}
      <div className="settings-row settings-actions">
        <button type="button" className="close" disabled={busy} onClick={() => answer("refused")}>
          Refuse
        </button>
        <button type="button" className="close" disabled={busy} data-primary onClick={() => answer("read")}>
          Allow read access
        </button>
      </div>
    </dialog>
  );
}
