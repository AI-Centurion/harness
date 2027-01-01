import { useRef, useState } from "react";
import { useSavedJiraAccount } from "../jira/jiraAccount";
import { isRemote } from "../transport";
import { AccountsPage } from "./accounts/AccountsPage";
import { AgentsInParallel } from "./AgentsInParallel";
import { BackupSetting } from "./BackupSetting";
import { GeneralPage } from "./GeneralPage";
import { JiraSettings } from "./JiraSettings";
import { MessagingSettings } from "./MessagingSettings";
import { PersonasPage } from "./personas/PersonasPage";
import { RemoteWorkPage } from "./remoteWork/RemoteWorkPage";
import { SlackSettings } from "./SlackSettings";
import { type Settings } from "./types";
import { useSavedSettings } from "./useSavedSettings";
import { useMessagingEnabled } from "./useMessagingEnabled";
import { type SettingsPage } from "./window/SettingsPageList";
import { SettingsWindow } from "./window/SettingsWindow";
import { WorkingTrees } from "./WorkingTrees";

// The app's settings. Each change is saved as it is made (useSavedSettings). `atRules` opens them at the Rules for
// agents section, with its last update shown.
export function SettingsDialog({ atRules = false, onClose, onSaved }: { atRules?: boolean; onClose: () => void; onSaved: (s: Settings) => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const { settings, error, save, saveWhenIdle, saveNow, showStored } = useSavedSettings(onSaved);
  const [accountCount, setAccountCount] = useState<number>();
  const [slackSignedIn, setSlackSignedIn] = useState<boolean>();
  const [messagingState, setMessagingState] = useState<string>();
  const jiraAccount = useSavedJiraAccount();
  const messagingEnabled = useMessagingEnabled();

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
    {
      name: "Slack",
      icon: "hash",
      state: slackSignedIn === undefined ? undefined : slackSignedIn ? "Signed in" : "Signed out",
      content: <SlackSettings showSignedIn={setSlackSignedIn} />,
    },
    messagingEnabled && { name: "Messaging", icon: "phone", state: messagingState, content: <MessagingSettings showState={setMessagingState} /> },
    {
      name: "Jira",
      icon: "checkbox",
      state: jiraAccount === undefined ? undefined : jiraAccount ? "Connected" : "Not connected",
      content: <JiraSettings />,
    },
    { name: "Backups", icon: "archive", content: <BackupSetting /> },
  ];
  return <SettingsWindow dialog={dialog} pages={pages.filter((p) => p !== false)} startPage={atRules ? "General" : undefined} error={error} close={() => void close()} onClose={onClose} />;
}
