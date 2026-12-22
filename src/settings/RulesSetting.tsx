import { useState } from "react";
import { DictatedTextarea } from "../dictation";
import { HelpTip } from "../HelpTip";
import { type Settings } from "./types";
import { type SaveSettings, type SaveSettingsWhenIdle } from "./useSavedSettings";

// The rules every agent gets. Reset to default asks first, as it replaces the user's text for good.
export function RulesSetting({ settings, save, saveWhenIdle }: { settings: Settings | null; save: SaveSettings; saveWhenIdle: SaveSettingsWhenIdle }) {
  const [resetting, setResetting] = useState(false);
  return (
    <>
      <div className="settings-row rules-head">
        <h3 id="rules-title">Rules for agents</h3>
        <HelpTip about="Rules for agents" id="rules-help">
          Queue agents and conversations both get these. Agents that are already running keep the rules they started with.
        </HelpTip>
        {settings && resetting ? (
          <>
            <span>Replace your rules with the default?</span>
            <span className="accounts-confirm">
              <button
                className="close"
                onClick={() => {
                  setResetting(false);
                  void save({ rules: settings.default_rules });
                }}
              >
                Replace
              </button>
              <button className="close" autoFocus onClick={() => setResetting(false)}>
                Cancel
              </button>
            </span>
          </>
        ) : (
          <button className="close" disabled={!settings || settings.rules === settings.default_rules} onClick={() => setResetting(true)}>
            Reset to default
          </button>
        )}
      </div>
      <p className="muted">Instructions given to every agent and conversation Harness starts.</p>
      <DictatedTextarea
        className="rules"
        aria-labelledby="rules-title"
        aria-describedby="rules-help"
        spellCheck={false}
        readOnly={!settings}
        value={settings?.rules ?? ""}
        onValue={(rules) => saveWhenIdle({ rules })}
      />
    </>
  );
}
