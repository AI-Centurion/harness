import { useEffect, useState } from "react";
import { invoke } from "../transport";
import { RelayStatus, type RemoteStatus } from "../phone";
import { OwnRelaySetting } from "./OwnRelaySetting";
import type { Settings } from "./types";

// The switch that shares Harness with the people invited to a chat, and this Mac's link to the relay they and the
// paired phones come in through, checked every 5 seconds, with the choice of relay. Shown on the Mac only.
export function SharingSetting({ settings, setSettings }: { settings: Settings | null; setSettings: (s: Settings) => void }) {
  const [status, setStatus] = useState<RemoteStatus | null>(null);
  useEffect(() => {
    const check = () => invoke<RemoteStatus>("remote_access").then(setStatus, () => {});
    check();
    const timer = setInterval(check, 5000);
    return () => clearInterval(timer);
  }, []);
  return (
    <>
      <div className="settings-row">
        <label>
          <input
            type="checkbox"
            disabled={!settings}
            checked={settings?.sharing ?? true}
            onChange={(e) => settings && setSettings({ ...settings, sharing: e.target.checked })}
          />{" "}
          Share Harness with the people you invite
        </label>
      </div>
      <p className="muted">
        They can read your projects and queues and talk with you in the chat. Switched off, the chat is hidden and only
        a paired phone gets in.
      </p>
      {status && <RelayStatus relay={status.relay} origin={status.relayOrigin} />}
      {status?.ownRelay.available && <OwnRelaySetting status={status} setStatus={setStatus} />}
    </>
  );
}
