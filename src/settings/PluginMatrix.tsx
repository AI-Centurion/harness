import { type Settings } from "./types";
import { type SaveSettings } from "./useSavedSettings";
import { HelpTip } from "../HelpTip";
import { HELP_LINKS } from "../helpLinks";

// Which Claude Code plugins each persona's agents load: a row per plugin, a column per persona. The organization's
// load for every agent and cannot be changed here; the user's are off for an agent unless ticked under its persona.
export function PluginMatrix({ settings, save }: { settings: Settings; save: SaveSettings }) {
  const { org, yours, allowed } = settings.plugins;
  const personas = settings.personas.personas;
  const toggle = (persona: string, id: string, on: boolean) => {
    const list = (allowed[persona] ?? []).filter((x) => x !== id);
    void save({ plugins: { ...settings.plugins, allowed: { ...allowed, [persona]: on ? [...list, id] : list } } });
  };
  return (
    <>
      <div className="settings-heading">
        <h3 id="plugins-title">Plugins</h3>
        <HelpTip about="Plugins" links={[HELP_LINKS.plugins]}>
          <p>
            A plugin can run code every time an agent starts, so your own plugins are off for Harness's agents unless you
            tick them here.
          </p>
          <p>
            Plugins your organization turns on load for every agent, and only your organization can turn them off. Plugins
            a repository turns on load as the repository says.
          </p>
        </HelpTip>
      </div>
      <p className="muted">
        The Claude Code plugins each persona's agents load.
      </p>
      {org.length + yours.length === 0 ? (
        <p className="muted">No plugins are installed.</p>
      ) : (
        <div className="plugin-matrix">
          <table aria-labelledby="plugins-title">
            <thead>
              <tr>
                <th scope="col">Plugin</th>
                {personas.map((p) => (
                  <th scope="col" key={p.name} className="slanted">
                    <span>{p.name}</span>
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {org.map((id) => (
                <tr key={`org-${id}`}>
                  <th scope="row">
                    {id} <span className="muted">(your organization)</span>
                  </th>
                  {personas.map((p) => (
                    <td key={p.name}>
                      <input type="checkbox" checked disabled aria-label={`${id} for ${p.name}: on, set by your organization`} />
                    </td>
                  ))}
                </tr>
              ))}
              {yours.map((id) => (
                <tr key={id}>
                  <th scope="row">{id}</th>
                  {personas.map((p) => (
                    <td key={p.name}>
                      <input
                        type="checkbox"
                        checked={allowed[p.name]?.includes(id) ?? false}
                        onChange={(e) => toggle(p.name, id, e.target.checked)}
                        aria-label={`${id} for ${p.name}`}
                      />
                    </td>
                  ))}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </>
  );
}
