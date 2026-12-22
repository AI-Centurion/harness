import { useRef } from "react";
import { useRemoteAccess } from "./useRemoteAccess";
import { PairingMain } from "./PairingMain";
import { AccessSwitch } from "./AccessSwitch";
import { PairedDevices } from "./PairedDevices";
import { NotifiedPhones } from "./NotifiedPhones";

// Phone access (src-tauri/src/remote.rs). Changes apply at once rather than on Save, since the pairing link needs the
// link to the relay that switching it on opens. Checked again every few seconds, so the relay link's state shows.
export function PairPhoneDialog({ onClose }: { onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const { status, phones, error, run } = useRemoteAccess(dialog);
  const on = status?.on;
  return (
    <dialog ref={dialog} className="connect pair" aria-labelledby="pair-title" onClose={onClose}>
      <h2 id="pair-title">Pair phone</h2>
      <p>
        Use Harness from your phone, on any network. The phone reaches this Mac through a relay on your own Cloudflare
        account, encrypted end to end: the relay passes on what it cannot read.
      </p>
      <PairingMain status={status} run={run} />
      {error && <p className="error">{error}</p>}
      <div className="pair-more">
        {on && <AccessSwitch run={run} />}
        <p id="phone-help" className="muted">
          A phone with full access can do all this window does, including typing into terminals; with read access it sees
          Harness and joins the chat. Only browsers that opened a pairing link get in. Applies at once.
        </p>
        {on && <PairedDevices />}
        {on && <NotifiedPhones phones={phones} run={run} />}
      </div>
      <div className="settings-row settings-actions">
        <button className="close" data-primary onClick={() => dialog.current?.close()}>
          Close
        </button>
      </div>
    </dialog>
  );
}
