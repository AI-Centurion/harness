import { type ComponentType, useRef, useState } from "react";
import { isRemote } from "../transport";
import { AccountsPage } from "./accounts/AccountsPage";
import { AgentsInParallel } from "./AgentsInParallel";
import { BackupSetting } from "./BackupSetting";
import { ConnectionsPage } from "./connections/ConnectionsPage";
import type { ServiceId } from "./connections/services";
import { useConnections } from "./connections/useConnections";
import { GeneralPage } from "./GeneralPage";
import { DiscordSettings } from "./DiscordSettings";
import { GoogleSettings } from "../google/GoogleSettings";
import { GmailSettings } from "./GmailSettings";
import { GoogleMessagesSettings } from "./GoogleMessagesSettings";
import { InstagramSettings } from "./InstagramSettings";
import { JiraSettings } from "./JiraSettings";
import { LinkedInSettings } from "./LinkedInSettings";
import { MessengerSettings } from "./MessengerSettings";
import { PersonasPage } from "./personas/PersonasPage";
import { RemoteWorkPage } from "./remoteWork/RemoteWorkPage";
import { SlackSettings } from "./SlackSettings";
import { TeamsSettings } from "./TeamsSettings";
import { TelegramSettings } from "./TelegramSettings";
import { type Settings } from "./types";
import { useSavedSettings } from "./useSavedSettings";
import { useMessagingEnabled } from "./useMessagingEnabled";
import { type SettingsPage } from "./window/SettingsPageList";
import { SettingsWindow } from "./window/SettingsWindow";
import { WhatsAppSettings } from "./WhatsAppSettings";
import { WorkingTrees } from "./WorkingTrees";

const SERVICE_PAGES: Record<ServiceId, ComponentType<{ showConnected: (connected: boolean) => void }>> = {
  slack: ({ showConnected }) => <SlackSettings showSignedIn={showConnected} />,
  jira: JiraSettings,
  whatsapp: WhatsAppSettings,
  google_messages: GoogleMessagesSettings,
  instagram: InstagramSettings,
  messenger: MessengerSettings,
  telegram: TelegramSettings,
  discord: DiscordSettings,
  linkedin: LinkedInSettings,
  gmail: GmailSettings,
  teams: TeamsSettings,
  google: GoogleSettings,
};

// What the phone's list shows beside a service; nothing while Harness cannot tell.
const CONNECTION_LABELS = { connected: "Connected", "not connected": "Not connected", unknown: undefined };

// The app's settings. Each change is saved as it is made (useSavedSettings). `atRules` opens them at the Rules for
// agents section, with its last update shown.
export function SettingsDialog({ atRules = false, onClose, onSaved }: { atRules?: boolean; onClose: () => void; onSaved: (s: Settings) => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const { settings, error, save, saveWhenIdle, saveNow, showStored } = useSavedSettings(onSaved);
  const [accountCount, setAccountCount] = useState<number>();
  const messagingEnabled = useMessagingEnabled();
  const connections = useConnections(messagingEnabled);

  // Stores what was typed just before. When that fails the window stays open with the error; closing again leaves it.
  async function close() {
    if (error || (await saveNow())) dialog.current?.close();
  }

  const pages: (SettingsPage | false)[] = [
    { name: "General", icon: "sliders", content: <GeneralPage settings={settings} save={save} saveWhenIdle={saveWhenIdle} showStored={showStored} atRules={atRules} /> },
    {
      name: "Limits",
      icon: "gauge",
      state: settings ? `${settings.agents_at_once} ${settings.agents_at_once === 1 ? "agent" : "agents"}` : undefined,
      content: (
        <>
          <AgentsInParallel settings={settings} saveWhenIdle={saveWhenIdle} />
          <WorkingTrees settings={settings} saveWhenIdle={saveWhenIdle} />
        </>
      ),
    },
    // The relay and the GitHub App are set up on the Mac only.
    !isRemote && { name: "Remote work", icon: "relay", content: <RemoteWorkPage settings={settings} save={save} /> },
    { name: "Accounts", icon: "person", state: accountCount?.toString(), content: <AccountsPage showCount={setAccountCount} /> },
    {
      name: "Personas",
      icon: "robot",
      state: settings?.personas.personas.length.toString(),
      content: <PersonasPage settings={settings} save={save} />,
    },
    { name: "Backups", icon: "archive", content: <BackupSetting /> },
    {
      name: "Connections",
      icon: "people",
      startsGroup: true,
      content: <ConnectionsPage connections={connections} comingSoon={messagingEnabled} />,
    },
    ...connections.services
      .filter((s) => connections.isChecked(s.id))
      .map(({ id, name, icon }): SettingsPage => {
        const ServicePage = SERVICE_PAGES[id];
        return { name, icon, state: CONNECTION_LABELS[connections.connections[id] ?? "unknown"], content: <ServicePage showConnected={connections.showConnected(id)} /> };
      }),
  ];
  return <SettingsWindow dialog={dialog} pages={pages.filter((p) => p !== false)} startPage={atRules ? "General" : undefined} error={error} close={() => void close()} onClose={onClose} />;
}
