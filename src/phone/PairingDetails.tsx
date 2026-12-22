import { useEffect, useState } from "react";
import { invoke } from "../transport";
import { type RemoteStatus } from "./remote";
import { PairingCode } from "./PairingCode";
import { RelayStatus } from "./RelayStatus";
import { ShareLink } from "../dialogs/ShareLink";

// The relay link, and a one-time pairing link with full access as a QR code. A new link is made only on New link.
export function PairingDetails({ status }: { status: RemoteStatus }) {
  const [tick, setTick] = useState(0);
  const [link, setLink] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    setLink(null);
    invoke<string>("pairing_link", { access: "full" }).then((l) => (setLink(l), setError(null)), (e) => setError(String(e)));
  }, [tick]);
  return (
    <div className="pair-main">
      {link && <PairingCode link={link} />}
      <div>
        <RelayStatus relay={status.relay} origin={status.relayOrigin} />
        <p>Scan with the phone's camera, or open this link on the phone:</p>
        {link && <ShareLink url={link} />}
        {error && <p className="error">{error}</p>}
        <div className="settings-row">
          <button type="button" className="close" onClick={() => setTick((t) => t + 1)}>
            New link
          </button>
          <span className="muted">It pairs one phone, within 10 minutes. Anyone who sees or photographs it can use it first.</span>
        </div>
      </div>
    </div>
  );
}
