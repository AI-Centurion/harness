import { type ReactNode, useRef } from "react";
import { isRemote } from "../transport";

const ALL_TABS = ["General", "Limits", "Remote connection", "Accounts", "Personas", "Slack", "Jira", "Backups"] as const;
export type SettingsTab = (typeof ALL_TABS)[number];

// The remote connection is set up on the Mac only.
const SETTINGS_TABS = ALL_TABS.filter((t) => !isRemote || t !== "Remote connection");

// An id holds no spaces: aria-controls would read them as more than one id.
const panelId = (id: string, t: SettingsTab) => `${id}-${t.replace(" ", "-")}`;
const tabId = (id: string, t: SettingsTab) => `${panelId(id, t)}-tab`;

// The content of the tab `name`. It stays mounted while another tab shows, so an open edit keeps its text.
export function SettingsPanel({ name, tab, id, children }: { name: SettingsTab; tab: SettingsTab; id: string; children: ReactNode }) {
  return (
    <div role="tabpanel" id={panelId(id, name)} aria-labelledby={tabId(id, name)} hidden={tab !== name}>
      {children}
    </div>
  );
}

// The tab row at the top of Settings. Arrow keys, Home and End move between tabs and select them.
export function SettingsTabs({ tab, setTab, id }: { tab: SettingsTab; setTab: (t: SettingsTab) => void; id: string }) {
  const row = useRef<HTMLDivElement>(null);
  const go = (t: SettingsTab) => {
    setTab(t);
    row.current?.querySelector<HTMLElement>(`#${CSS.escape(tabId(id, t))}`)?.focus();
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
          id={tabId(id, t)}
          role="tab"
          aria-selected={tab === t}
          aria-controls={panelId(id, t)}
          tabIndex={tab === t ? 0 : -1}
          onClick={() => setTab(t)}
        >
          {t}
        </button>
      ))}
    </div>
  );
}
