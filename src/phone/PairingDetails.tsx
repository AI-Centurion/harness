import { useEffect, useState } from "react";
import { invoke } from "../transport";
import { type PairAccess, type RemoteStatus } from "./remote";
import { PairingCode } from "./PairingCode";
import { RelayStatus } from "./RelayStatus";
import { ShareLink } from "../dialogs/ShareLink";

// The relay link, a choice of Full or Read access, and a one-time pairing link for it as a QR code. A new link is made
// each time the choice changes, or on New link.
export function PairingDetails({ status }: { status: RemoteStatus }) {
  const [access, setAccess] = useState<PairAccess>("full");
  const [tick, setTick] = useState(0);
  const [link, setLink] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    setLink(null);
    invoke<string>("pairing_link", { access }).then((l) => (setLink(l), setError(null)), (e) => setError(String(e)));
  }, [access, tick]);
  return (
    <div className="pair-main">
      {link && <PairingCode link={link} />}
      <div>
        <RelayStatus relay={status.relay} origin={status.relayOrigin} />
        <AccessChoice access={access} setAccess={setAccess} />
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

function AccessChoice({ access, setAccess }: { access: PairAccess; setAccess: (a: PairAccess) => void }) {
  return (
    <fieldset className="settings-row pair-access">
      <legend>The phone gets</legend>
      <label>
        <input type="radio" name="pair-access" checked={access === "full"} onChange={() => setAccess("full")} /> Full access
      </label>
      <label>
        <input type="radio" name="pair-access" checked={access === "read"} onChange={() => setAccess("read")} /> Read access
      </label>
    </fieldset>
  );
}
