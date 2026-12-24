import { useCallback, useEffect, useState } from "react";
import { HelpTip } from "../../HelpTip";
import { type RemoteStatus } from "../../phone";
import { invoke } from "../../transport";
import { type Settings } from "../types";
import { type SaveSettings } from "../useSavedSettings";
import { SettingsCard } from "../window/SettingsCard";
import { Switch } from "../window/SettingsRow";
import { GitHubRunnersCard } from "./GitHubRunnersCard";
import { NeedsRelay } from "./NeedsRelay";
import { RelayCard } from "./RelayCard";

// The relay that phones, invited people and GitHub runners reach this Mac through, then the two things that need it:
// sharing Harness and queue items on GitHub runners. Shown on the Mac only.
export function RemoteWorkPage({ settings, save }: { settings: Settings | null; save: SaveSettings }) {
  const [status, setStatus] = useRemoteStatus();
  const relaySetUp = status ? status.relayOrigin !== null : null;
  return (
    <>
      <RelayCard status={status} setStatus={setStatus} />
      <SettingsCard
        icon="people"
        tone="pr"
        title="Remote Harness sharing"
        waiting={relaySetUp === false}
        help={
          <HelpTip about="Remote Harness sharing">
            People you invite can read your projects and queues and talk with you in the chat. Switched off, the chat is hidden and only a paired
            phone gets in. To pair a phone, use Pair phone at the bottom of the sidebar.
          </HelpTip>
        }
        end={
          relaySetUp === false ? (
            <NeedsRelay />
          ) : (
            <Switch
              aria-label="Remote Harness sharing"
              disabled={!settings || !relaySetUp}
              on={settings?.sharing ?? true}
              setOn={(sharing) => save({ sharing })}
            />
          )
        }
      />
      <GitHubRunnersCard relaySetUp={relaySetUp} />
    </>
  );
}

// This Mac's link to the relay, null until the Mac has answered: checked every 5 seconds, every second while it connects.
function useRemoteStatus() {
  const [status, setStatus] = useState<RemoteStatus | null>(null);
  const connecting = status?.relay.state === "connecting";
  const check = useCallback(() => void invoke<RemoteStatus>("remote_access").then(setStatus, () => {}), []);
  useEffect(check, [check]);
  useEffect(() => {
    const timer = setInterval(check, connecting ? 1000 : 5000);
    return () => clearInterval(timer);
  }, [check, connecting]);
  return [status, setStatus] as const;
}
