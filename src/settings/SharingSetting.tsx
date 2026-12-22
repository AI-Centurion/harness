import { useCallback, useEffect, useState } from "react";
import { invoke } from "../transport";
import { OwnRelaySetting, RelayStatus, type RemoteStatus } from "../phone";
import type { Settings } from "./types";
import { HelpTip } from "../HelpTip";

// The switch that shares Harness with the people invited to a chat, and this Mac's link to the relay they and the
// paired phones come in through, checked every 5 seconds, or every second while it connects, with the relay's setup.
// Shown on the Mac only.
export function SharingSetting({ settings, setSettings }: { settings: Settings | null; setSettings: (s: Settings) => void }) {
  const [status, setStatus] = useState<RemoteStatus | null>(null);
  const connecting = status?.relay.state === "connecting";
  const check = useCallback(() => void invoke<RemoteStatus>("remote_access").then(setStatus, () => {}), []);
  useEffect(check, [check]);
  useEffect(() => {
    const timer = setInterval(check, connecting ? 1000 : 5000);
    return () => clearInterval(timer);
  }, [check, connecting]);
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
        <HelpTip about="Share Harness">
          They can read your projects and queues and talk with you in the chat. Switched off, the chat is hidden and only a
          paired phone gets in.
        </HelpTip>
      </div>
      {status && <RelayStatus relay={status.relay} origin={status.relayOrigin} />}
      {status && <OwnRelaySetting status={status} setStatus={setStatus} />}
    </>
  );
}
