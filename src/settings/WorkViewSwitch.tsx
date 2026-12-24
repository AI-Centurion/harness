import { useState } from "react";
import { invoke } from "../transport";
import { setWorkView } from "../project/workView";
import { type Settings } from "./types";
import { type SaveSettings } from "./useSavedSettings";
import { HelpTip } from "../HelpTip";
import { SwitchRow } from "./window/SettingsRow";

// The switch for the sidebar's Work group. set_work_view stores it; `save` only shows it, as save_settings leaves it
// out.
export function WorkViewSwitch({ settings, save }: { settings: Settings | null; save: SaveSettings }) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const choose = (on: boolean) => {
    if (!settings) return;
    setBusy(true);
    setError(null);
    invoke("set_work_view", { on })
      .then(() => {
        setWorkView(on);
        void save({ work_view: on });
      }, (e) => setError(String(e)))
      .finally(() => setBusy(false));
  };
  return (
    <>
      <SwitchRow
        icon="layers"
        name="Show the Work group"
        help={
          <HelpTip about="Show the Work group">
            Lists a project's pull requests in the sidebar with their agents and working trees under each, then the agents and conversations with
            no pull request, in place of the Pull requests, Agents and Working trees groups.
          </HelpTip>
        }
        disabled={!settings || busy}
        on={settings?.work_view ?? false}
        setOn={choose}
      />
      {error && <p className="error">{error}</p>}
    </>
  );
}
