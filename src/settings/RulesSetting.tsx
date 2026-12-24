import { useState } from "react";
import { DictatedTextarea } from "../dictation";
import { HelpTip } from "../HelpTip";
import { type Settings } from "./types";
import { type SaveSettings, type SaveSettingsWhenIdle } from "./useSavedSettings";
import { ConfirmRow } from "./window/ConfirmRow";
import { SettingsCard, SettingsCardBody } from "./window/SettingsCard";

// The rules every agent gets. Reset to default asks first, as it replaces the user's text for good.
export function RulesSetting({ settings, save, saveWhenIdle }: { settings: Settings | null; save: SaveSettings; saveWhenIdle: SaveSettingsWhenIdle }) {
  const [resetting, setResetting] = useState(false);
  return (
    <SettingsCard
      icon="document"
      tone="accent"
      title="Rules for agents"
      titleId="rules-title"
      help={
        <HelpTip about="Rules for agents" id="rules-help">
          Instructions given to every agent and conversation Harness starts. Agents that are already running keep the rules they started with.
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
