import { useId } from "react";
import { HelpTip } from "../HelpTip";
import { PhoneNotifications } from "../phone";
import { isRemote } from "../transport";
import { OvernightSetting } from "./OvernightSetting";
import { RulesSetting } from "./RulesSetting";
import { ThemeSetting } from "./ThemeSetting";
import { type Settings } from "./types";
import { type SaveSettings, type SaveSettingsWhenIdle, type ShowStoredSettings } from "./useSavedSettings";
import { SettingsRows } from "./window/SettingsCard";
import { SettingsRow, SwitchRow } from "./window/SettingsRow";
import { WorkViewSwitch } from "./WorkViewSwitch";

type Props = { settings: Settings | null; save: SaveSettings; saveWhenIdle: SaveSettingsWhenIdle; showStored: ShowStoredSettings; atRules: boolean };

export function GeneralPage(props: Props) {
  const { settings, save } = props;
  return (
    <>
      <RulesSetting {...props} />
      {isRemote && (
        <SettingsRows title="This phone">
          <PhoneNotifications />
        </SettingsRows>
      )}
      <MacSettings {...props} />
      <SettingsRows title="Appearance">
        <ThemeSetting settings={settings} save={save} />
        <WorkViewSwitch settings={settings} save={save} />
        <SwitchRow
          icon="keyboard"
          name="Show keyboard shortcuts on buttons"
          help={<HelpTip about="Show keyboard shortcuts on buttons">Shows the keys that open New chat and New item on those buttons.</HelpTip>}
          disabled={!settings}
          on={settings?.show_shortcuts ?? true}
          setOn={(on) => save({ show_shortcuts: on })}
        />
        <SwitchRow
          icon="gauge"
          name="Show system project"
          help={
            <HelpTip about="Show system project">
              Lists System, where the triager, judge, context mapper, Slack, issue-reporter and leftover-reviewer agents run.
            </HelpTip>
          }
          disabled={!settings}
          on={settings?.show_system_project ?? false}
          setOn={(on) => save({ show_system_project: on })}
        />
      </SettingsRows>
      <OvernightSetting {...props} />
    </>
  );
}

// What applies to the Mac itself. The phone can change it too, except for what shows or restarts on the Mac.
function MacSettings({ settings, save, saveWhenIdle }: Props) {
  const foldersId = useId();
  return (
    <SettingsRows title={isRemote ? "Your Mac" : "This Mac"}>
      {!isRemote && (
        <SwitchRow icon="bell" name="Notifications" disabled={!settings} on={settings?.notify_mac ?? true} setOn={(on) => save({ notify_mac: on })} />
      )}
      <SwitchRow
        icon="sound"
        name="Sound when something needs you"
        disabled={!settings}
        on={settings?.chimes ?? true}
        setOn={(on) => save({ chimes: on })}
      />
      <SwitchRow
        icon="sun"
        name={isRemote ? "Keep the Mac awake" : "Keep this Mac awake"}
        help={
          <HelpTip about="keeping the Mac awake">
            While Harness is open, so the phone can reach it and agents keep working. Closing the lid still puts it to sleep.
          </HelpTip>
        }
        disabled={!settings}
        on={settings?.keep_awake ?? true}
        setOn={(on) => save({ keep_awake: on })}
      />
      {!isRemote && (
        <SwitchRow
          icon="refresh"
          name="Restart for new versions"
          help={<HelpTip about="Restart for new versions">Restarts Harness by itself when a new version is available.</HelpTip>}
          disabled={!settings}
          on={settings?.auto_update ?? false}
          setOn={(on) => save({ auto_update: on })}
        />
      )}
      <SettingsRow
        icon="folder"
        name="Folders location"
        htmlFor={foldersId}
        help={
          <HelpTip about="Folders location" id="folders-location-help">
            Add project context lists the folders inside this one.
          </HelpTip>
        }
        wide
      >
        <input
          id={foldersId}
          aria-describedby="folders-location-help"
          autoComplete="off"
          spellCheck={false}
          disabled={!settings}
          value={settings?.folders_location ?? ""}
          onChange={(e) => saveWhenIdle({ folders_location: e.target.value })}
        />
      </SettingsRow>
    </SettingsRows>
  );
}
