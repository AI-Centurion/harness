import { useEffect, useState } from "react";
import { ShareLink } from "../dialogs/ShareLink";
import { SettingsCard, SettingsCardBody } from "../settings/window/SettingsCard";
import { invoke } from "../transport";
import { PairingCode } from "./PairingCode";

// A one-time pairing link with full access, as a QR code and as text. A new link is made only on New link.
export function PairingLinkCard() {
  const [tick, setTick] = useState(0);
  const [link, setLink] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    setLink(null);
    invoke<string>("pairing_link", { access: "full" }).then((l) => (setLink(l), setError(null)), (e) => setError(String(e)));
  }, [tick]);
  return (
    <SettingsCard
      icon="qrCode"
      tone="pr"
      title="Pair a new phone"
      end={
        <button type="button" className="close" onClick={() => setTick((t) => t + 1)}>
          New link
        </button>
      }
    >
      {link && (
        <SettingsCardBody>
          <div className="pairing">
            <PairingCode link={link} />
            <div>
              <p>Scan the code with the phone's camera, or open the link below on the phone.</p>
              <p className="settings-note">Keep this QR code and URL secret. Valid for 10 minutes</p>
            </div>
            <ShareLink url={link} />
          </div>
        </SettingsCardBody>
      )}
      {error && <p className="error">{error}</p>}
    </SettingsCard>
  );
}
