import { useId, useState } from "react";
import { invoke, isRemote } from "../transport";
import { DictatedTextarea } from "../dictation";
import { MODELS } from "../util";
import { ClaudeAccounts } from "../accounts";
import { PhoneNotifications } from "../phone";
import { setChimesOn } from "../app/useChimes";
import { PERMISSION_MODES, type Plugins, type Settings } from "./types";
import { SettingsForm } from "./SettingsForm";
import { clampTrees, WorkingTrees } from "./WorkingTrees";
import { OvernightSetting } from "./OvernightSetting";
import { WorkViewSwitch } from "./WorkViewSwitch";
import { ThemeSetting } from "./ThemeSetting";
import { type SettingsTab, SettingsTabs } from "./SettingsTabs";
import { Personas } from "./Personas";
import { SlackSettings } from "./SlackSettings";
import { BackupSetting } from "./BackupSetting";
import { SharingSetting } from "./SharingSetting";
import { HelpTip } from "../HelpTip";
import { HELP_LINKS } from "../helpLinks";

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
          model: s.model,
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
          permissionMode: s.permission_mode,
          agentMode: s.agent_mode,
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
          {/* Every panel stays mounted, so an open persona edit keeps its text when the tab changes. */}
          <div role="tabpanel" id={`${tabsId}-General`} aria-labelledby={`${tabsId}-General-tab`} hidden={tab !== "General"}>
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
            <div className="settings-row">
              <label>
                Model for Meta{" "}
                <select
                  disabled={!settings}
                  value={settings?.model ?? ""}
                  onChange={(e) => settings && setSettings({ ...settings, model: e.target.value })}
                >
                  <option value="">Claude Code's default</option>
                  {MODELS.map((m) => (
                    <option key={m} value={m}>
                      {m}
                    </option>
                  ))}
                </select>
              </label>
            </div>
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
            {!isRemote && <SharingSetting settings={settings} setSettings={setSettings} />}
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
            <div className="settings-row count-row">
              <label>
                Agents in parallel{" "}
                <input
                  type="number"
                  min={1}
                  aria-describedby="agents-at-once-help"
                  disabled={!settings}
                  value={settings?.agents_at_once ?? 1}
                  onChange={(e) => settings && setSettings({ ...settings, agents_at_once: Math.max(1, Math.floor(Number(e.target.value)) || 1) })}
                />
              </label>
              <HelpTip about="Agents in parallel" id="agents-at-once-help">
                How many queue items are worked on at the same time, across all projects. Each runs its own Claude Code.
              </HelpTip>
              {settings?.ram_gb != null && settings.recommended_agents != null && (
                <span className="muted">
                  recommended: RAM {settings.ram_gb} GB / 4 = {settings.recommended_agents}
                </span>
              )}
            </div>
            <WorkingTrees settings={settings} setSettings={setSettings} />
            <div className="settings-row">
              <label className="folders-location">
                Permission mode for workers{" "}
                <select
                  aria-describedby="permission-mode-help"
                  disabled={!settings}
                  value={settings?.permission_mode ?? ""}
                  onChange={(e) => settings && setSettings({ ...settings, permission_mode: e.target.value })}
                >
                  <option value="">Claude's default</option>
                  {PERMISSION_MODES.map((m) => (
                    <option key={m} value={m}>
                      {m}
                    </option>
                  ))}
                </select>
              </label>
              <HelpTip about="Permission mode for workers" id="permission-mode-help" links={[HELP_LINKS.permissionModes]}>
                The permission mode queue workers and conversations start in.
              </HelpTip>
            </div>
            <div className="settings-row">
              <label className="folders-location">
                How new agents run{" "}
                <select
                  aria-describedby="agent-mode-help"
                  disabled={!settings}
                  value={settings?.agent_mode ?? "json"}
                  onChange={(e) => settings && setSettings({ ...settings, agent_mode: e.target.value })}
                >
                  <option value="json">Without a terminal</option>
                  <option value="terminal">In a terminal</option>
                </select>
              </label>
              <HelpTip about="How new agents run" id="agent-mode-help" links={[HELP_LINKS.headless, HELP_LINKS.tmux]}>
                <p>How queue workers, conversations and Meta started from now on run.</p>
                <p>
                  Without a terminal, Claude Code runs in the background, answers come from Harness's own question cards,
                  and an agent stopped by a sleep or restart of the Mac starts again by itself; the Terminal tab on its
                  page moves it into a terminal.
                </p>
                <p>In a terminal, each has a tmux pane you can open.</p>
              </HelpTip>
            </div>
          </div>
          <div role="tabpanel" id={`${tabsId}-Accounts`} aria-labelledby={`${tabsId}-Accounts-tab`} hidden={tab !== "Accounts"}>
            <ClaudeAccounts />
          </div>
          <div role="tabpanel" id={`${tabsId}-Personas`} aria-labelledby={`${tabsId}-Personas-tab`} hidden={tab !== "Personas"}>
            <Personas settings={settings} setSettings={setSettings} />
          </div>
          <div role="tabpanel" id={`${tabsId}-Slack`} aria-labelledby={`${tabsId}-Slack-tab`} hidden={tab !== "Slack"}>
            <SlackSettings />
          </div>
          <div role="tabpanel" id={`${tabsId}-Backups`} aria-labelledby={`${tabsId}-Backups-tab`} hidden={tab !== "Backups"}>
            <BackupSetting />
          </div>
        </>
      )}
    </SettingsForm>
  );
}
