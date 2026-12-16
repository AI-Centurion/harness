import { useRef } from "react";
import { readPairingUrl } from "./remote";
import { useRemoteAccess } from "./useRemoteAccess";
import { PairingMain } from "./PairingMain";
import { AccessSwitch } from "./AccessSwitch";
import { PairedPhones } from "./PairedPhones";

// Phone access (see remote.rs). Changes apply at once rather than on Save, since the address and token shown come
// from the server that switching it on starts. Checked again every few seconds, so Tailscale starting shows up.
export function PairPhoneDialog({ onClose }: { onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const { status, phones, error, run } = useRemoteAccess(dialog);
  const url = readPairingUrl(status);
  const on = status?.on;
  return (
    <dialog ref={dialog} className="connect pair" aria-labelledby="pair-title" onClose={onClose}>
      <h2 id="pair-title">Pair phone</h2>
      <p>Use Harness from your phone. Both need Tailscale on, signed in to the same network.</p>
      <PairingMain status={status} url={url} run={run} />
      {error && <p className="error">{error}</p>}
      <div className="pair-more">
        {on && <AccessSwitch run={run} />}
        <p id="phone-help" className="muted">
          The phone's browser can then do all this window does, including typing into terminals. Only devices on your
          Tailscale network that enter the pairing token can reach it. Applies at once.
        </p>
        {on && url && <PairedPhones phones={phones} run={run} />}
      </div>
      <div className="settings-row settings-actions">
        <button className="close" data-primary onClick={() => dialog.current?.close()}>
          Close
        </button>
      </div>
    </dialog>
  );
}
