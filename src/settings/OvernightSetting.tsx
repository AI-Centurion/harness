import { type Settings } from "./types";
import { type SaveSettings, type SaveSettingsWhenIdle } from "./useSavedSettings";
import { HelpTip } from "../HelpTip";
import { HELP_LINKS } from "../helpLinks";

// The switch for improvement work on idle projects at 3 am, and the weekly usage from which a project's account is
// too busy for it; the slider waits while the switch is off.
export function OvernightSetting({ settings, save, saveWhenIdle }: { settings: Settings | null; save: SaveSettings; saveWhenIdle: SaveSettingsWhenIdle }) {
  const on = settings?.overnight_enabled ?? false;
  const threshold = settings?.overnight_threshold ?? 70;
  return (
    <>
      <div className="settings-row overnight-row">
        <label>
          <input
            type="checkbox"
            disabled={!settings}
            checked={on}
            onChange={(e) => save({ overnight_enabled: e.target.checked })}
          />{" "}
          Improve idle projects overnight
        </label>
        <HelpTip about="Improve idle projects overnight" links={[HELP_LINKS.usageLimits]}>
          <p>
            At 3 am, while Harness is open, each project with no open pull requests and an empty queue gets one pull
            request that cleans up its worst code, and a Production project also gets a security review. These pull
            requests never merge by themselves.
          </p>
          <p>
            A project is skipped when the Claude account its work would run on has used that share of its weekly limit or
            more.
          </p>
        </HelpTip>
        <label className="overnight-threshold">
          Below{" "}
          <input
            type="range"
            min={0}
            max={100}
            aria-label="Weekly usage limit for overnight work"
            aria-valuetext={`${threshold}% of the weekly limit`}
            disabled={!settings || !on}
            value={threshold}
            onChange={(e) => saveWhenIdle({ overnight_threshold: Number(e.target.value) })}
          />{" "}
          {threshold}% weekly usage
        </label>
      </div>
    </>
  );
}
