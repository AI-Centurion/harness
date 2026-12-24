import { useId } from "react";
import { AUTO } from "../../accountNames";
import { HelpTip } from "../../HelpTip";
import { SettingsCard } from "../../settings/window/SettingsCard";
import { SettingsRow } from "../../settings/window/SettingsRow";
import { isRemote } from "../../transport";
import { type Account, type Project } from "../../util";
import { GitHubRunnerAccount } from "./GitHubRunnerAccount";
import { type ProjectSettings } from "../ProjectSettingsDialog";

// `accounts` and `settings` are null while they load.
export function ProjectAccountsPage(props: {
  project: Project;
  accounts: Account[] | null;
  settings: ProjectSettings | null;
  busy: boolean;
  setAccount: (account: string) => void;
}) {
  const { project, accounts, settings, busy, setAccount } = props;
  const id = useId();
  return (
    <SettingsCard
      icon="person"
      tone="agent-say"
      title="Claude account"
      help={
        <HelpTip about="Claude account">
          <p>Which account this project's agents use. Agents that are already running keep theirs.</p>
          <p>
            Sessions on an added account cannot use Remote Control or the claude.ai connectors, publish artifacts, or load the skills of your
            claude.ai account; those on Main login can.
          </p>
        </HelpTip>
      }
    >
      <SettingsRow
        icon="mac"
        name={isRemote ? "On your Mac" : "On this Mac"}
        htmlFor={id}
        help={
          <HelpTip about="the account on the Mac">
            Automatic starts on the first account below its "Switch at" share and moves to the next when one reaches it. With one account chosen,
            the project never switches, also not at its usage limit.
          </HelpTip>
        }
      >
        <select id={id} disabled={!accounts || busy} value={project.automatic ? AUTO : (project.account ?? "")} onChange={(e) => setAccount(e.target.value)}>
          <option value={AUTO}>Automatic</option>
          <option value="">Main login</option>
          {accounts?.map((a) => (
            <option key={a.name} value={a.name}>
              {a.kind === "deepseek" ? `${a.name} (DeepSeek)` : a.name}
            </option>
          ))}
        </select>
      </SettingsRow>
      <GitHubRunnerAccount projectId={project.id} accounts={accounts} settings={settings} />
    </SettingsCard>
  );
}
