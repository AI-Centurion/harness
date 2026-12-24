import { useId } from "react";
import { AUTO, MAIN } from "../../accountNames";
import { HelpTip } from "../../HelpTip";
import { SettingsRow } from "../window/SettingsRow";
import { type RunnerToken } from "./useRunnerToken";

export function ClaudeTokenChoice({ token: { chosen, choose, accounts } }: { token: RunnerToken }) {
  const id = useId();
  return (
    <SettingsRow
      icon="swap"
      name="Claude token"
      htmlFor={id}
      help={
        <HelpTip about="Claude token">
          <p>
            Automatic uses the first account that has a token and is below its "Switch at" share. Harness saves that token to the repository just
            before each run.
          </p>
          <p>A project can choose another account in its own settings.</p>
        </HelpTip>
      }
    >
      <select id={id} disabled={chosen === null || !accounts} value={chosen ?? AUTO} onChange={(e) => choose(e.target.value)}>
        <option value={AUTO}>Automatic</option>
        <option value={MAIN}>Main login</option>
        {accounts?.map((name) => (
          <option key={name} value={name}>
            {name}
          </option>
        ))}
      </select>
    </SettingsRow>
  );
}
