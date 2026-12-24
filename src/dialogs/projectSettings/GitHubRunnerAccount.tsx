import { useId, useState } from "react";
import { AUTO, MAIN } from "../../accountNames";
import { HelpTip } from "../../HelpTip";
import { SettingsRow } from "../../settings/window/SettingsRow";
import { invoke } from "../../transport";
import { type Account } from "../../util";
import { type ProjectSettings } from "../ProjectSettingsDialog";

const labelOf = (account: string) => (account === AUTO ? "Automatic" : account === MAIN ? "Main login" : account);

// The Claude account of the project's runs on GitHub: the app's choice unless the project has its own.
export function GitHubRunnerAccount(props: { projectId: string; accounts: Account[] | null; settings: ProjectSettings | null }) {
  const { projectId, accounts, settings } = props;
  const id = useId();
  // The choice made here, null until there is one.
  const [changed, setChanged] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const chosen = changed ?? settings?.github_runner_account ?? "";

  function choose(account: string) {
    const before = changed;
    setChanged(account);
    setError(null);
    invoke("set_project_github_runner_account", { id: projectId, account }).catch((e) => {
      setChanged(before);
      setError(String(e));
    });
  }

  return (
    <>
      <SettingsRow
        icon="github"
        name="On GitHub runners"
        htmlFor={id}
        help={
          <HelpTip about="the account on GitHub runners">
            App setting follows the Claude token chosen in Settings, under Remote work. Any other choice is for this project only. DeepSeek accounts
            cannot be used on GitHub runners.
          </HelpTip>
        }
      >
        <select id={id} disabled={!settings || !accounts} value={chosen} onChange={(e) => choose(e.target.value)}>
          <option value="">App setting{settings && ` (${labelOf(settings.app_github_runner_account)})`}</option>
          <option value={AUTO}>Automatic</option>
          <option value={MAIN}>Main login</option>
          {accounts
            ?.filter((a) => a.kind === "claude")
            .map((a) => (
              <option key={a.name} value={a.name}>
                {a.name}
              </option>
            ))}
        </select>
      </SettingsRow>
      {error && <p className="error">{error}</p>}
    </>
  );
}
