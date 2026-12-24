import { HelpTip } from "../../HelpTip";
import { SettingsCard } from "../../settings/window/SettingsCard";
import { SettingsRow, Switch } from "../../settings/window/SettingsRow";
import { baseName, type Folder, type PrVisibility, type Project } from "../../util";

// `choices` with the folder `path` set to `choice`; undefined, the default, is not stored.
function withChoice<T>(choices: Record<string, T>, path: string, choice: T | undefined): Record<string, T> {
  const { [path]: _, ...rest } = choices;
  return choice === undefined ? rest : { ...rest, [path]: choice };
}

type Props = {
  project: Project;
  busy: boolean;
  setPrVisibility: (choices: Record<string, PrVisibility>) => void;
  setDependabotPrs: (on: boolean, overrides: Record<string, boolean>) => void;
};

// Which pull requests the project's list shows, for each of its repositories.
export function PullRequestsPage({ project, busy, setPrVisibility, setDependabotPrs }: Props) {
  const { project_contexts: folders, pr_visibility: visibility, dependabot_prs: dependabotOn, dependabot_overrides: overrides } = project;
  return (
    <>
      <SettingsCard
        icon="pullRequest"
        tone="pr"
        title="Pull requests to show"
        help={
          <HelpTip about="Pull requests to show">
            <p>
              Relevant lists the pull requests you opened, reviewed, were asked to review or commented on, and those whose branch is checked out on
              this Mac. "Show all" in the list shows the rest.
            </p>
            <p>
              One that a Harness agent opened counts as yours only in that agent's project. The count beside the project's name covers only relevant
              ones that are ready to merge.
            </p>
          </HelpTip>
        }
      >
        {folders.length === 0 && <SettingsRow name={<span className="settings-hint">Add a repository to this project to choose</span>} />}
        {folders.map((f) => (
          <RepositoryChoice
            key={f.path}
            folder={f}
            label={`Pull requests shown from ${baseName(f.path)}`}
            disabled={busy}
            value={visibility[f.path] ?? "relevant"}
            choose={(mode) => setPrVisibility(withChoice(visibility, f.path, mode === "relevant" ? undefined : (mode as PrVisibility)))}
            options={{ relevant: "Relevant", all: "All", none: "None" }}
          />
        ))}
      </SettingsCard>
      <SettingsCard
        icon="refresh"
        tone="series-1"
        title="Dependabot pull requests"
        help={
          <HelpTip about="Dependabot pull requests">
            Lists Dependabot's pull requests with yours, and counts them beside the project's name when they are ready to merge.
            {folders.length > 1 && " Each repository follows the switch unless you choose otherwise."}
          </HelpTip>
        }
        end={<Switch aria-label="Dependabot pull requests" disabled={busy} on={dependabotOn} setOn={(on) => setDependabotPrs(on, overrides)} />}
      >
        {folders.length > 1 &&
          folders.map((f) => {
            const own = overrides[f.path];
            return (
              <RepositoryChoice
                key={f.path}
                folder={f}
                label={`Dependabot pull requests from ${baseName(f.path)}`}
                disabled={busy}
                value={own === undefined ? "" : own ? "show" : "hide"}
                choose={(v) => setDependabotPrs(dependabotOn, withChoice(overrides, f.path, v ? v === "show" : undefined))}
                options={{ "": "Project setting", show: "Show", hide: "Hide" }}
              />
            );
          })}
      </SettingsCard>
    </>
  );
}

// One repository's row with its choice. `options` maps each value to its text.
function RepositoryChoice(props: {
  folder: Folder;
  label: string;
  disabled: boolean;
  value: string;
  choose: (value: string) => void;
  options: Record<string, string>;
}) {
  const { folder, label, disabled, value, choose, options } = props;
  return (
    <SettingsRow icon="repository" name={<span title={folder.path}>{baseName(folder.path)}</span>}>
      <select aria-label={label} disabled={disabled} value={value} onChange={(e) => choose(e.target.value)}>
        {Object.entries(options).map(([v, text]) => (
          <option key={v} value={v}>
            {text}
          </option>
        ))}
      </select>
    </SettingsRow>
  );
}
