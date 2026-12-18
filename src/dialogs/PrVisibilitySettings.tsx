import { baseName, type Folder, type PrVisibility } from "../util";

type Choices = Record<string, PrVisibility>;

// The choices as saved: a folder left on "relevant", the default, is not stored.
export function setChoice(choices: Choices, path: string, mode: PrVisibility): Choices {
  const { [path]: _, ...rest } = choices;
  return mode === "relevant" ? rest : { ...rest, [path]: mode };
}

// Whether two maps from folder path to a choice hold the same choices.
export const sameChoices = <T,>(a: Record<string, T>, b: Record<string, T>) => Object.keys(a).length === Object.keys(b).length && Object.keys(a).every((k) => a[k] === b[k]);

// "Which PRs should be shown": for each of the project's folders, which of its repository's pull requests the list shows.
export function PrVisibilitySettings({ folders, choices, disabled, onChange }: {
  folders: Folder[];
  choices: Choices | undefined;
  disabled: boolean;
  onChange: (choices: Choices) => void;
}) {
  return (
    <>
      <h3 id="pr-visibility-title">Which PRs should be shown</h3>
      {folders.length === 0 && <p className="muted">Add a repository to this project to choose.</p>}
      {folders.map((f) => {
        const mode = choices?.[f.path] ?? "relevant";
        return (
          <div key={f.path}>
            <div className="settings-row">
              <label title={f.path}>
                {baseName(f.path)}{" "}
                <select
                  aria-label={`PRs shown from ${baseName(f.path)}`}
                  aria-describedby="pr-visibility-help"
                  disabled={!choices || disabled}
                  value={mode}
                  onChange={(e) => choices && onChange(setChoice(choices, f.path, e.target.value as PrVisibility))}
                >
                  <option value="relevant">Only relevant</option>
                  <option value="none">None</option>
                  <option value="all">All</option>
                </select>
              </label>
            </div>
            {mode === "none" && (
              <p className="muted" role="status">
                No PRs of this repo will be shown
              </p>
            )}
          </div>
        );
      })}
      <p id="pr-visibility-help" className="muted">
        Only relevant lists the pull requests you opened, reviewed, were asked to review or commented on, and those whose
        branch is checked out in a working tree on this computer; "Show all" in the list shows the rest. A pull request a
        Harness agent opened counts as yours only in the project whose agent opened it; in other projects it is listed only if
        you reviewed it, were asked to review it, commented on it, or have its branch checked out here. The count beside the
        project's name counts only relevant ones that are ready to merge, and none from a repository set to None.
      </p>
    </>
  );
}
