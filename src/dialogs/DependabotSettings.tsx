import { baseName, type Folder } from "../util";

type Dependabot = { on: boolean; overrides: Record<string, boolean> };

// The "Show Dependabot pull requests" checkbox, its explanation, then with more than one folder each folder's own choice.
export function DependabotSettings({ folders, value, disabled, onChange }: {
  folders: Folder[];
  value: Dependabot | undefined;
  disabled: boolean;
  onChange: (value: Dependabot) => void;
}) {
  const multi = folders.length > 1;
  return (
    <>
      <div className="settings-row">
        <label>
          <input
            type="checkbox"
            aria-describedby="dependabot-help"
            disabled={!value || disabled}
            checked={value?.on ?? true}
            onChange={(e) => value && onChange({ ...value, on: e.target.checked })}
          />{" "}
          Show Dependabot pull requests
        </label>
      </div>
      <p id="dependabot-help" className="muted">
        Lists Dependabot's pull requests with yours and the ones you review, and counts them beside the project's name
        when they are ready to merge.
        {multi && " Each repository follows the checkbox unless you choose Show or Hide for it."}
      </p>
      {multi &&
        folders.map((f) => {
          const own = value?.overrides[f.path];
          return (
            <div className="settings-row" key={f.path}>
              <label title={f.path}>
                {baseName(f.path)}{" "}
                <select
                  aria-describedby="dependabot-help"
                  disabled={!value || disabled}
                  value={own === undefined ? "" : own ? "show" : "hide"}
                  onChange={(e) => {
                    if (!value) return;
                    const { [f.path]: _, ...rest } = value.overrides;
                    const v = e.target.value;
                    onChange({ ...value, overrides: v ? { ...rest, [f.path]: v === "show" } : rest });
                  }}
                >
                  <option value="">Use project setting</option>
                  <option value="show">Show</option>
                  <option value="hide">Hide</option>
                </select>
              </label>
            </div>
          );
        })}
    </>
  );
}
