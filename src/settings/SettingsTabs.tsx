import { useRef } from "react";

const SETTINGS_TABS = ["General", "Accounts", "Personas", "Slack", "Backups"] as const;
export type SettingsTab = (typeof SETTINGS_TABS)[number];

// The tab row at the top of Settings. Arrow keys, Home and End move between tabs and select them.
export function SettingsTabs({ tab, setTab, id }: { tab: SettingsTab; setTab: (t: SettingsTab) => void; id: string }) {
  const row = useRef<HTMLDivElement>(null);
  const go = (t: SettingsTab) => {
    setTab(t);
    row.current?.querySelector<HTMLElement>(`#${CSS.escape(`${id}-${t}-tab`)}`)?.focus();
  };
  return (
    <div
      ref={row}
      className="settings-tabs"
      role="tablist"
      aria-label="Settings"
      onKeyDown={(e) => {
        const i = SETTINGS_TABS.indexOf(tab);
        const n = SETTINGS_TABS.length;
        const to = { ArrowRight: (i + 1) % n, ArrowLeft: (i + n - 1) % n, Home: 0, End: n - 1 }[e.key];
        if (to === undefined) return;
        e.preventDefault();
        go(SETTINGS_TABS[to]);
      }}
    >
      {SETTINGS_TABS.map((t) => (
        <button
          key={t}
          id={`${id}-${t}-tab`}
          role="tab"
          aria-selected={tab === t}
          aria-controls={`${id}-${t}`}
          tabIndex={tab === t ? 0 : -1}
          onClick={() => setTab(t)}
        >
          {t}
        </button>
      ))}
    </div>
  );
}
