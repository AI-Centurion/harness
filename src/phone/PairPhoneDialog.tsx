import { useRef } from "react";
import { CloseButton } from "../settings/window/CloseButton";
import { NotifiedPhones } from "./NotifiedPhones";
import { PairedDevices } from "./PairedDevices";
import { PairingLinkCard } from "./PairingLinkCard";
import { PhoneAccessCard } from "./PhoneAccessCard";
import { useRemoteAccess } from "./useRemoteAccess";

// Phone access (src-tauri/src/remote.rs), drawn as one page of a settings window. Changes apply at once, since the
// pairing link needs the link to the relay that switching it on opens. Checked again every few seconds, so the relay
// link's state shows.
export function PairPhoneDialog({ onClose }: { onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const { status, phones, error, run } = useRemoteAccess(dialog);
  return (
    <dialog ref={dialog} className="settings-window pair-phone" aria-labelledby="pair-title" onClose={onClose}>
      <div className="settings-window-main">
        <div className="settings-window-head" data-drags-dialog>
          <h3 id="pair-title">Pair phone</h3>
          <CloseButton close={() => dialog.current?.close()} />
        </div>
        <PhoneAccessCard status={status} run={run} />
        {status?.on && (
          <>
            <PairingLinkCard />
            <PairedDevices />
            <NotifiedPhones phones={phones} run={run} />
          </>
        )}
        {error && (
          <p className="error settings-window-error" role="alert">
            {error}
          </p>
        )}
      </div>
    </dialog>
  );
}
