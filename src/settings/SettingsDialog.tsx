import { useId, useState } from "react";
import { invoke, isRemote } from "../transport";
import { DictatedTextarea } from "../dictation";
import { ClaudeAccounts } from "../accounts";
import { PhoneNotifications } from "../phone";
import { setChimesOn } from "../app/useChimes";
import { type Plugins, type Settings } from "./types";
import { SettingsForm } from "./SettingsForm";
import { AgentsInParallel } from "./AgentsInParallel";
import { clampTrees, WorkingTrees } from "./WorkingTrees";
import { OvernightSetting } from "./OvernightSetting";
import { WorkViewSwitch } from "./WorkViewSwitch";
import { ThemeSetting } from "./ThemeSetting";
import { SettingsPanel, type SettingsTab, SettingsTabs } from "./SettingsTabs";
import { Personas } from "./Personas";
import { SlackSettings } from "./SlackSettings";
import { BackupSetting } from "./BackupSetting";
import { RemoteConnection } from "./RemoteConnection";
import { HelpTip } from "../HelpTip";

// `onSaved` gets the values once they are stored, so the app applies them without a restart.
export function SettingsDialog({ onClose, onSaved }: { onClose: () => void; onSaved: (s: Settings) => void }) {
  const [tab, setTab] = useState<SettingsTab>("General");
  const tabsId = useId();
  return (
    <SettingsForm
      title="Settings"
      load={() =>
        Promise.all([invoke<Omit<Settings, "plugins">>("get_settings"), invoke<Plugins>("get_plugins")]).then(([s, plugins]) => ({ ...s, plugins }))
      }
      save={(s) =>
        invoke("save_settings", {
          rules: s.rules,
          foldersLocation: s.folders_location,
          notifyMac: s.notify_mac,
          autoUpdate: s.auto_update,
          keepAwake: s.keep_awake,
          chimes: s.chimes,
          showSystemProject: s.show_system_project,
          overnightEnabled: s.overnight_enabled,
          overnightThreshold: s.overnight_threshold,
          sharing: s.sharing,
          agentsAtOnce: s.agents_at_once,
          workingTreesTotal: clampTrees(s.working_trees_total),
          personas: s.personas.personas,
          newerPending: Object.keys(s.personas.newer),
          // Only personas that still exist: a deleted one's choices go with it.
          pluginAllowed: Object.fromEntries(s.personas.personas.map((p) => [p.name, s.plugins.allowed[p.name] ?? []])),
        }).then(() => {
          setChimesOn(s.chimes);
          onSaved(s);
        })
      }
      onClose={onClose}
    >
      {(settings, setSettings) => (
        <>
          <SettingsTabs tab={tab} setTab={setTab} id={tabsId} />
          <SettingsPanel name="General" tab={tab} id={tabsId}>
            <div className="settings-row rules-head">
              <h3 id="rules-title">Rules for agents</h3>
              <HelpTip about="Rules for agents" id="rules-help">
                Queue agents and conversations both get these. Agents that are already running keep the rules they started with.
              </HelpTip>
              <button
                className="close"
                disabled={!settings}
                onClick={() => settings && setSettings({ ...settings, rules: settings.default_rules })}
              >
                Reset to default
              </button>
            </div>
            <p className="muted">Instructions given to every agent and conversation Harness starts.</p>
            <DictatedTextarea
              className="rules"
              aria-labelledby="rules-title"
              aria-describedby="rules-help"
              spellCheck={false}
              readOnly={!settings}
              value={settings?.rules ?? ""}
              onValue={(rules) => settings && setSettings({ ...settings, rules })}
            />
            {isRemote ? (
              <PhoneNotifications />
            ) : (
              <div className="settings-row">
                <label>
                  <input
                    type="checkbox"
                    disabled={!settings}
                    checked={settings?.notify_mac ?? true}
                    onChange={(e) => settings && setSettings({ ...settings, notify_mac: e.target.checked })}
                  />{" "}
                  Notifications on this Mac
                </label>
              </div>
            )}
            {!isRemote && (
              <div className="settings-row">
                <label>
                  <input
                    type="checkbox"
                    disabled={!settings}
                    checked={settings?.auto_update ?? false}
                    onChange={(e) => settings && setSettings({ ...settings, auto_update: e.target.checked })}
                  />{" "}
                  Restart automatically when a new version is available
                </label>
              </div>
            )}
            <div className="settings-row">
              <label>
                <input
                  type="checkbox"
                  disabled={!settings}
                  checked={settings?.keep_awake ?? true}
                  onChange={(e) => settings && setSettings({ ...settings, keep_awake: e.target.checked })}
                />{" "}
                Keep this Mac awake while Harness is open
              </label>
              <HelpTip about="Keep this Mac awake">
                So the phone can reach it and agents keep working. Closing the lid still puts it to sleep.
              </HelpTip>
            </div>
            <OvernightSetting settings={settings} setSettings={setSettings} />
            <div className="settings-row">
              <label>
                <input
                  type="checkbox"
                  disabled={!settings}
                  checked={settings?.chimes ?? true}
                  onChange={(e) => settings && setSettings({ ...settings, chimes: e.target.checked })}
                />{" "}
                Play a sound when something needs you
              </label>
            </div>
            <div className="settings-row">
              <label>
                <input
                  type="checkbox"
                  disabled={!settings}
                  checked={settings?.show_system_project ?? false}
                  onChange={(e) => settings && setSettings({ ...settings, show_system_project: e.target.checked })}
                />{" "}
                Show system project
              </label>
              <HelpTip about="Show system project">
                Lists System, where the triager, judge, context mapper, Slack and issue-reporter agents run.
              </HelpTip>
            </div>
            <ThemeSetting settings={settings} setSettings={setSettings} />
            <WorkViewSwitch settings={settings} setSettings={setSettings} />
            <div className="settings-row">
              <label className="folders-location">
                Folders location{" "}
                <input
                  aria-describedby="folders-location-help"
                  autoComplete="off"
                  spellCheck={false}
                  disabled={!settings}
                  value={settings?.folders_location ?? ""}
                  onChange={(e) => settings && setSettings({ ...settings, folders_location: e.target.value })}
                />
              </label>
              <HelpTip about="Folders location" id="folders-location-help">
                Add project context lists the folders inside this one.
              </HelpTip>
            </div>
          </SettingsPanel>
          <SettingsPanel name="Limits" tab={tab} id={tabsId}>
            <p className="muted">Keep agents from slowing this Mac down or filling its disk.</p>
            <AgentsInParallel settings={settings} setSettings={setSettings} />
            <WorkingTrees settings={settings} setSettings={setSettings} />
          </SettingsPanel>
          {!isRemote && (
            <SettingsPanel name="Remote connection" tab={tab} id={tabsId}>
              <RemoteConnection settings={settings} setSettings={setSettings} />
            </SettingsPanel>
          )}
          <SettingsPanel name="Accounts" tab={tab} id={tabsId}>
            <ClaudeAccounts />
          </SettingsPanel>
          <SettingsPanel name="Personas" tab={tab} id={tabsId}>
            <Personas settings={settings} setSettings={setSettings} />
          </SettingsPanel>
          <SettingsPanel name="Slack" tab={tab} id={tabsId}>
            <SlackSettings />
          </SettingsPanel>
          <SettingsPanel name="Backups" tab={tab} id={tabsId}>
            <BackupSetting />
          </SettingsPanel>
        </>
      )}
    </SettingsForm>
  );
}
