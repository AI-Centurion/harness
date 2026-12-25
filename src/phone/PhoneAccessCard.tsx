import { HelpTip } from "../HelpTip";
import { SettingsCard } from "../settings/window/SettingsCard";
import { SettingsRow, Switch } from "../settings/window/SettingsRow";
import { invoke } from "../transport";
import { RelayPill, relayHost, relayText } from "./RelayPill";
import { type RemoteStatus, type RunRemote } from "./remote";

// Switches phone access on and off, and shows the relay that phones reach this Mac through.
export function PhoneAccessCard({ status, run }: { status: RemoteStatus | null; run: RunRemote }) {
  return (
    <SettingsCard
      icon="phone"
      tone="accent"
      title="Phone access"
      help={
        <HelpTip about="Phone access" id="phone-help">
          <p>
            Use Harness from your phone, on any network. The phone reaches this Mac through a relay on your own Cloudflare account, encrypted end to
            end: the relay passes on what it cannot read.
          </p>
          <p>A paired phone can do all this window does, including typing into terminals. Only browsers that opened a pairing link get in.</p>
        </HelpTip>
      }
      end={
        status && (
          <Switch
            aria-label="Phone access"
            describedBy="phone-help"
            on={status.on}
            setOn={(on) => void run(invoke<RemoteStatus>("set_remote_access", { on }))}
          />
        )
      }
    >
      {status && !status.on && <SettingsRow icon="qrCode" name={<span className="muted">Switch on to pair a phone</span>} />}
      {status?.on && status.relayOrigin && (
        <SettingsRow icon="relay" name="Relay" note={status.relay.error ? relayText(status.relay, status.relayOrigin) : relayHost(status.relayOrigin)}>
          <RelayPill status={status} />
        </SettingsRow>
      )}
    </SettingsCard>
  );
}
