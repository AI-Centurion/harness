import { type ReactNode } from "react";
import { type Tone, toneStyle } from "../window/SettingsCard";
import { SettingsIcon, type SettingsIconName } from "../window/SettingsIcon";
import { COMING_SOON } from "./services";
import type { Connections } from "./useConnections";

// Every service Harness can connect to, in two columns. Checking one adds its settings page, where it is connected and
// disconnected; unchecking removes the page, once it is disconnected. `comingSoon`: whether to list the services planned.
export function ConnectionsPage({ connections, comingSoon }: { connections: Connections; comingSoon: boolean }) {
  const { services, connections: states, isChecked, check, uncheck } = connections;
  return (
    <>
      <p className="settings-note">Check a service to add its settings page.</p>
      <section className="settings-card connection-list" aria-label="Services">
        {services.map((s) => {
          const connected = states[s.id] === "connected";
          const checked = isChecked(s.id);
          return <ServiceCheckbox key={s.id} {...s} note={connected ? "Connected" : s.note} checked={checked} disabled={connected} onChange={() => (checked ? uncheck(s) : check(s.id))} />;
        })}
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
