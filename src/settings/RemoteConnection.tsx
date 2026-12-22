import { useCallback, useEffect, useState } from "react";
import { invoke } from "../transport";
import { OwnRelaySetting, RelayStatus, type RemoteStatus } from "../phone";
import type { Settings } from "./types";
import { type SaveSettings } from "./useSavedSettings";
import { HelpTip } from "../HelpTip";

// The Remote connection tab: the setup of the relay that paired phones and invited people come in through, this Mac's
// link to it, checked every 5 seconds, or every second while it connects, and the switch that shares Harness with the
// people invited to a chat. Shown on the Mac only.
export function RemoteConnection({ settings, save }: { settings: Settings | null; save: SaveSettings }) {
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
      <p className="muted">
        Your phone and the people you invite reach this Mac through a relay on your own Cloudflare account.
        {status && !status.relayOrigin && " Once it is set up, Pair phone shows at the bottom of the sidebar."}
      </p>
      {status && <OwnRelaySetting status={status} setStatus={setStatus} />}
      {status && <RelayStatus relay={status.relay} origin={status.relayOrigin} />}
      <div className="settings-row">
        <label>
          <input
            type="checkbox"
            disabled={!settings}
            checked={settings?.sharing ?? true}
            onChange={(e) => save({ sharing: e.target.checked })}
          />{" "}
          Share Harness with the people you invite
        </label>
        <HelpTip about="Share Harness">
          They can read your projects and queues and talk with you in the chat. Switched off, the chat is hidden and only a
          paired phone gets in.
        </HelpTip>
      </div>
    </>
  );
}
