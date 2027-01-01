import { type ReactNode, useState } from "react";
import { isRemote } from "../../transport";
import { ConfirmRow } from "../window/ConfirmRow";
import { type Tone, toneStyle } from "../window/SettingsCard";
import { SettingsIcon, type SettingsIconName } from "../window/SettingsIcon";
import { COMING_SOON, type Service } from "./services";
import type { Connections } from "./useConnections";

// Every service Harness can connect to, in two columns. Checking one adds its settings page; unchecking removes it, after
// a question when it is connected. `comingSoon`: whether to list the services planned.
export function ConnectionsPage({ connections, comingSoon }: { connections: Connections; comingSoon: boolean }) {
  const { services, connections: states, isChecked, check, uncheck, disconnect } = connections;
  const [asking, setAsking] = useState<Service | null>(null);
  const [disconnecting, setDisconnecting] = useState(false);
  const [error, setError] = useState<string | null>(null);

  function toggle(service: Service) {
    setError(null);
    setAsking(null);
    if (!isChecked(service.id)) check(service.id);
    else if (states[service.id] === "connected") setAsking(service);
    else uncheck(service);
  }
  async function disconnectAsked(service: Service) {
    setDisconnecting(true);
    await disconnect(service).catch((e) => setError(String(e)));
    setDisconnecting(false);
    setAsking(null);
  }

  return (
    <>
      <p className="settings-note">Check a service to add its settings page.</p>
      <section className="settings-card connection-list" aria-label="Services">
        {services.map((s) => {
          const connected = states[s.id] === "connected";
          return (
            <ServiceCheckbox
              key={s.id}
              {...s}
              note={connected ? "Connected" : s.note}
              checked={isChecked(s.id)}
              // A service is disconnected on the Mac only.
              disabled={disconnecting || (connected && isRemote)}
              onChange={() => toggle(s)}
            />
          );
        })}
        {asking && (
          <ConfirmRow
            question={
              <>
                Disconnect {asking.name} and remove its page?
                {asking.loses && <small>{asking.loses}</small>}
              </>
            }
            action="Disconnect"
            busy={disconnecting}
            onYes={() => void disconnectAsked(asking)}
            onCancel={() => setAsking(null)}
          />
        )}
        {error && <p className="error">{error}</p>}
      </section>
      {comingSoon && (
        <>
          <h4 className="settings-rows-title">Coming soon</h4>
          <section className="settings-card connection-list" aria-label="Coming soon">
            {COMING_SOON.map((s) => (
              <ServiceCheckbox key={s.name} {...s} checked={false} disabled comingSoon />
            ))}
          </section>
        </>
      )}
    </>
  );
}

function ServiceCheckbox(props: { name: string; icon: SettingsIconName; tone: Tone; note?: ReactNode; checked: boolean; disabled?: boolean; comingSoon?: boolean; onChange?: () => void }) {
  const { name, icon, tone, note, checked, disabled, comingSoon, onChange } = props;
  return (
    <label className="connection" data-coming-soon={comingSoon || undefined}>
      <span className="settings-card-icon" style={toneStyle(tone)}>
        <SettingsIcon name={icon} size={18} />
      </span>
      <span className="settings-line-name">
        {name}
        {note && <small>{note}</small>}
      </span>
      <input type="checkbox" aria-label={name} checked={checked} disabled={disabled} onChange={() => onChange?.()} />
    </label>
  );
}
