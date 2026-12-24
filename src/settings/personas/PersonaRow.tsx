import { type Persona } from "../../util";
import { SettingsIcon } from "../window/SettingsIcon";
import { SettingsRow } from "../window/SettingsRow";

// A persona in the list. `hasNewer`: an update brought a newer default than the user's edited copy.
export function PersonaRow({ persona, hasNewer, onOpen }: { persona: Persona; hasNewer: boolean; onOpen: () => void }) {
  const name = persona.name || "(no name)";
  return (
    <SettingsRow
      icon={persona.role ? "robot" : "person"}
      name={name}
      note={
        <>
          {persona.description}
          {hasNewer && " (a newer default is available)"}
        </>
      }
    >
      {persona.model && <span className="settings-badge">{persona.model}</span>}
      <button className="settings-icon-button" aria-label={`Open ${name}`} title={`Open ${name}`} onClick={onOpen}>
        <SettingsIcon name="chevron" />
      </button>
    </SettingsRow>
  );
}
