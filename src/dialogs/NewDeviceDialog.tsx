import { useEffect, useRef, useState } from "react";
import { invoke } from "../transport";
import { type Device, type Whoami, day } from "../sharing";
import { DeviceList } from "./DeviceList";

// Asks the owner what a browser may do that holds a key this Mac knows but whose pairing link was used already or too
// old. Lists their devices that have access, each with Remove.
export function NewDeviceDialog({
  request,
  devices,
  me,
  onDone,
  onClose,
}: {
  request: Device;
  devices: Device[];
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
  const answer = (access: Device["access"]) => run("decide_device", { key: request.key, access }, true);
  const remove = (key: string) => run("remove_device", { key }, false);

  const allowed = devices.filter((d) => d.key !== request.key && (d.access === "full" || d.access === "read"));
  return (
    <dialog ref={dialog} className="connect new-device" aria-labelledby="new-device-title" onClose={onClose} onCancel={(e) => busy && e.preventDefault()}>
      <h2 id="new-device-title">A device wants access</h2>
      <div className="device-box">
        <strong>{request.name}</strong>
        <span className="muted">asked {day(request.added_at)}, with a pairing link that was used already or too old</span>
      </div>
      <p>
        Read access lets it see all of Harness and join the chat. It can't message Claude, change the queue or type in
        terminals. Full access lets it do all this window does. Refuse it unless you opened that link yourself.
      </p>
      <h3>Your devices</h3>
      <ul className="list">
        <li className="settings-row person">
          <span>
            <span>This Mac</span>
            <span className="muted">{[me.mac, "full access"].filter(Boolean).join(" · ")}</span>
          </span>
        </li>
        <DeviceList devices={allowed} busy={busy} onRemove={remove} />
      </ul>
      {error && <p className="error">{error}</p>}
      <div className="settings-row settings-actions">
        <button type="button" className="close" disabled={busy} onClick={() => answer("refused")}>
          Refuse
        </button>
        <button type="button" className="close" disabled={busy} data-primary onClick={() => answer("read")}>
          Allow read access
        </button>
        <button type="button" className="close" disabled={busy} onClick={() => answer("full")}>
          Allow full access
        </button>
      </div>
    </dialog>
  );
}
