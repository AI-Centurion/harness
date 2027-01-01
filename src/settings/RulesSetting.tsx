import { useEffect, useState } from "react";
import { DictatedTextarea } from "../dictation";
import { HelpTip } from "../HelpTip";
import { type Settings } from "./types";
import { RulesUpdateDetails } from "./RulesUpdateDetails";
import { type SaveSettings, type SaveSettingsWhenIdle, type ShowStoredSettings } from "./useSavedSettings";
import { ConfirmRow } from "./window/ConfirmRow";
import { SettingsCard, SettingsCardBody } from "./window/SettingsCard";

type Props = { settings: Settings | null; save: SaveSettings; saveWhenIdle: SaveSettingsWhenIdle; showStored: ShowStoredSettings; atRules: boolean };

// The rules every agent gets, and their last update. Reset to default asks first, as it replaces the user's text for
// good. `atRules` scrolls to them and unfolds the update.
export function RulesSetting({ settings, save, saveWhenIdle, showStored, atRules }: Props) {
  const [resetting, setResetting] = useState(false);
  useEffect(() => {
    if (atRules) document.getElementById("rules-title")?.scrollIntoView({ block: "nearest" });
  }, []);
  return (
    <SettingsCard
      icon="document"
      tone="accent"
      title="Rules for agents"
      titleId="rules-title"
      help={
        <HelpTip about="Rules for agents" id="rules-help">
          Instructions given to every agent and conversation Harness starts. Agents that are already running keep the rules they started with. When
          Harness has new default rules, it merges them into yours at start: rules you added or removed stay so, and where you and the new default
          changed the same rule, yours is kept. Restore previous rules puts back your rules from before the last update.
        </HelpTip>
      }
      end={
        <button className="close" disabled={!settings || resetting || settings.rules === settings.default_rules} onClick={() => setResetting(true)}>
          Reset to default
        </button>
      }
    >
      {settings && resetting && (
        <ConfirmRow
          question="Replace your rules with the default?"
          action="Replace"
          onYes={() => {
            setResetting(false);
            void save({ rules: settings.default_rules });
          }}
          onCancel={() => setResetting(false)}
        />
      )}
      <SettingsCardBody>
        <RulesUpdateDetails open={atRules} onRestored={(rules) => showStored({ rules })} />
        <DictatedTextarea
          aria-labelledby="rules-title"
          aria-describedby="rules-help"
          spellCheck={false}
          readOnly={!settings}
          value={settings?.rules ?? ""}
          onValue={(rules) => saveWhenIdle({ rules })}
        />
      </SettingsCardBody>
    </SettingsCard>
  );
}
