import { useId, useRef, useState } from "react";
import { isRemote } from "../transport";
import { ClaudeAccounts } from "../accounts";
import { PhoneNotifications } from "../phone";
import { useModal } from "../about/useModal";
import { type Settings } from "./types";
import { useSavedSettings } from "./useSavedSettings";
import { RulesSetting } from "./RulesSetting";
import { AgentsInParallel } from "./AgentsInParallel";
import { WorkingTrees } from "./WorkingTrees";
import { OvernightSetting } from "./OvernightSetting";
import { WorkViewSwitch } from "./WorkViewSwitch";
import { ThemeSetting } from "./ThemeSetting";
import { SettingsPanel, type SettingsTab, SettingsTabs } from "./SettingsTabs";
import { Personas } from "./Personas";
import { SlackSettings } from "./SlackSettings";
import { JiraSettings } from "./JiraSettings";
import { BackupSetting } from "./BackupSetting";
import { RemoteConnection } from "./RemoteConnection";
import { GitHubAppSetting } from "./GitHubAppSetting";
import { HelpTip } from "../HelpTip";

// The app's settings. Each change is saved as it is made (useSavedSettings), so the dialog has only Close.
export function SettingsDialog({ onClose, onSaved }: { onClose: () => void; onSaved: (s: Settings) => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  useModal(dialog);
  const titleId = useId();
  const [tab, setTab] = useState<SettingsTab>("General");
  const tabsId = useId();
  const { settings, error, save, saveWhenIdle, saveNow } = useSavedSettings(onSaved);

  // Stores what was typed just before. When that fails the dialog stays open with the error; closing again leaves it.
  async function close() {
    if (error || (await saveNow())) dialog.current?.close();
  }

  return (
    <dialog
      ref={dialog}
      className="connect settings"
      aria-labelledby={titleId}
      onClose={onClose}
      onCancel={(e) => {
        e.preventDefault();
        void close();
      }}
    >
      <h2 id={titleId}>Settings</h2>
      <SettingsTabs tab={tab} setTab={setTab} id={tabsId} />
      <SettingsPanel name="General" tab={tab} id={tabsId}>
        <RulesSetting settings={settings} save={save} saveWhenIdle={saveWhenIdle} />
        {isRemote ? (
          <PhoneNotifications />
        ) : (
          <div className="settings-row">
            <label>
              <input
                type="checkbox"
                disabled={!settings}
                checked={settings?.notify_mac ?? true}
                onChange={(e) => save({ notify_mac: e.target.checked })}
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
                onChange={(e) => save({ auto_update: e.target.checked })}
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
              onChange={(e) => save({ keep_awake: e.target.checked })}
            />{" "}
            Keep this Mac awake while Harness is open
          </label>
          <HelpTip about="Keep this Mac awake">
            So the phone can reach it and agents keep working. Closing the lid still puts it to sleep.
          </HelpTip>
        </div>
        <OvernightSetting settings={settings} save={save} saveWhenIdle={saveWhenIdle} />
        <div className="settings-row">
          <label>
            <input
              type="checkbox"
              disabled={!settings}
              checked={settings?.chimes ?? true}
              onChange={(e) => save({ chimes: e.target.checked })}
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
              onChange={(e) => save({ show_system_project: e.target.checked })}
            />{" "}
            Show system project
          </label>
          <HelpTip about="Show system project">
            Lists System, where the triager, judge, context mapper, Slack and issue-reporter agents run.
          </HelpTip>
        </div>
        <ThemeSetting settings={settings} save={save} />
        <WorkViewSwitch settings={settings} save={save} />
        <div className="settings-row">
          <label className="folders-location">
            Folders location{" "}
            <input
              aria-describedby="folders-location-help"
              autoComplete="off"
              spellCheck={false}
              disabled={!settings}
              value={settings?.folders_location ?? ""}
              onChange={(e) => saveWhenIdle({ folders_location: e.target.value })}
            />
          </label>
          <HelpTip about="Folders location" id="folders-location-help">
            Add project context lists the folders inside this one.
          </HelpTip>
        </div>
      </SettingsPanel>
      <SettingsPanel name="Limits" tab={tab} id={tabsId}>
        <p className="muted">Keep agents from slowing this Mac down or filling its disk.</p>
        <AgentsInParallel settings={settings} saveWhenIdle={saveWhenIdle} />
        <WorkingTrees settings={settings} save={save} saveWhenIdle={saveWhenIdle} />
      </SettingsPanel>
      {!isRemote && (
        <SettingsPanel name="Remote connection" tab={tab} id={tabsId}>
          <RemoteConnection settings={settings} save={save} />
          <GitHubAppSetting />
        </SettingsPanel>
      )}
      <SettingsPanel name="Accounts" tab={tab} id={tabsId}>
        <ClaudeAccounts />
      </SettingsPanel>
      <SettingsPanel name="Personas" tab={tab} id={tabsId}>
        <Personas settings={settings} save={save} />
      </SettingsPanel>
      <SettingsPanel name="Slack" tab={tab} id={tabsId}>
        <SlackSettings />
      </SettingsPanel>
      <SettingsPanel name="Jira" tab={tab} id={tabsId}>
        <JiraSettings />
      </SettingsPanel>
      <SettingsPanel name="Backups" tab={tab} id={tabsId}>
        <BackupSetting />
      </SettingsPanel>
      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
      <div className="settings-row settings-close">
        <button className="close" data-primary onClick={close}>
          Close
        </button>
      </div>
    </dialog>
  );
}
