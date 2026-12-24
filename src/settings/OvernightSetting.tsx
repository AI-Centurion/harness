import { useId } from "react";
import { type Settings } from "./types";
import { type SaveSettings, type SaveSettingsWhenIdle } from "./useSavedSettings";
import { HelpTip } from "../HelpTip";
import { HELP_LINKS } from "../helpLinks";
import { SettingsRows } from "./window/SettingsCard";
import { SettingsRow, SwitchRow } from "./window/SettingsRow";

// The switch for improvement work on idle projects at 3 am, and the weekly usage from which a project's account is
// too busy for it; the slider waits while the switch is off.
export function OvernightSetting({ settings, save, saveWhenIdle }: { settings: Settings | null; save: SaveSettings; saveWhenIdle: SaveSettingsWhenIdle }) {
  const on = settings?.overnight_enabled ?? false;
  const threshold = settings?.overnight_threshold ?? 70;
  const thresholdId = useId();
  return (
    <SettingsRows title="Overnight">
      <SwitchRow
        icon="moon"
        name="Improve idle projects"
        help={
          <HelpTip about="Improve idle projects">
            At 3 am, while Harness is open, each project with no open pull requests and an empty queue gets one pull request that cleans up its
            worst code. A Production project also gets a security review. These pull requests never merge by themselves.
          </HelpTip>
        }
        disabled={!settings}
        on={on}
        setOn={(overnight_enabled) => save({ overnight_enabled })}
      />
      <SettingsRow
        icon="gauge"
        name="Only below"
        htmlFor={thresholdId}
        help={
          <HelpTip about="the weekly usage limit for overnight work" links={[HELP_LINKS.usageLimits]}>
            A project is skipped when the Claude account its work would run on has used this share of its weekly limit or more.
          </HelpTip>
        }
        wide
      >
        <input
          id={thresholdId}
          type="range"
          min={0}
          max={100}
          aria-label="Weekly usage limit for overnight work"
          aria-valuetext={`${threshold}% of the weekly limit`}
          disabled={!settings || !on}
          value={threshold}
          onChange={(e) => saveWhenIdle({ overnight_threshold: Number(e.target.value) })}
        />
        <output className="settings-hint">{threshold}% of weekly usage</output>
      </SettingsRow>
    </SettingsRows>
  );
}
