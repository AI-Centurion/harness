import { DictatedTextarea } from "../dictation";
import { MODELS, type Persona } from "../util";
import { NewerDefault } from "./NewerDefault";
import { HelpTip } from "../HelpTip";
import { HELP_LINKS } from "../helpLinks";

// A persona's fields as text, to show a newer default next to the user's copy.
const personaText = (p: Persona) =>
  [
    `Description: ${p.description}`,
    `Model: ${p.model || "No model of its own"}`,
    `Tools: ${p.tools || "Every tool"}`,
    "",
    p.body,
  ].join("\n");

// The open persona's fields, its newer default if an update brought one, and Cancel and Save.
export function PersonaEditor({
  draft,
  setDraft,
  newer,
  onTakeNewer,
  onKeepMine,
  onCancel,
  onSave,
}: {
  draft: Persona;
  setDraft: (update: (d: Persona | null) => Persona | null) => void;
  newer: Persona | undefined;
  onTakeNewer: (newer: Persona) => void;
  onKeepMine: () => void;
  onCancel: () => void;
  onSave: () => void;
}) {
  const edit = (change: Partial<Persona>) => setDraft((d) => d && { ...d, ...change });
  return (
    <div className="persona-edit">
      <div className="settings-row">
        <label className="folders-location">
          Name{" "}
          <input
            aria-describedby="persona-name-help"
            autoComplete="off"
            spellCheck={false}
            readOnly={!!draft.role}
            value={draft.name}
            onChange={(e) => edit({ name: e.target.value })}
          />
        </label>
        <HelpTip about="Persona name" id="persona-name-help">
          {draft.role ? "Harness's own agents keep their names." : "Lower-case letters, digits and hyphens."}
        </HelpTip>
        <label>
          Model{" "}
          <select value={draft.model} onChange={(e) => edit({ model: e.target.value })}>
            <option value="">{draft.role ? "Harness's default" : "No model of its own"}</option>
            {MODELS.map((m) => (
              <option key={m} value={m}>
                {m}
              </option>
            ))}
          </select>
        </label>
      </div>
      <div className="settings-row">
        <label className="folders-location">
          Description <input autoComplete="off" value={draft.description} onChange={(e) => edit({ description: e.target.value })} />
        </label>
      </div>
      {draft.role ? (
        <div className="settings-row">
          <span className="muted">Tools: {draft.tools || "the Harness tools only"}</span>
          <HelpTip about="Persona tools">Harness sets these, so the agent's answers keep the shape Harness reads.</HelpTip>
        </div>
      ) : (
        <>
          <div className="settings-row">
            <label className="folders-location">
              Tools{" "}
              <input aria-describedby="persona-tools-help" autoComplete="off" spellCheck={false} value={draft.tools} onChange={(e) => edit({ tools: e.target.value })} />
            </label>
            <HelpTip about="Persona tools" id="persona-tools-help" links={[HELP_LINKS.tools]}>
              Claude Code tool names, separated by commas, for example Bash, Read, Edit. Leave empty for every tool.
            </HelpTip>
          </div>
        </>
      )}
      <DictatedTextarea
        className="rules"
        aria-label={`Instructions for ${draft.name}`}
        spellCheck={false}
        value={draft.body}
        onValue={(body) => edit({ body })}
      />
      {newer && <NewerDefault what="this persona" text={personaText(newer)} useNew={() => onTakeNewer(newer)} keep={onKeepMine} />}
      <div className="settings-row settings-actions">
        <button className="close" onClick={onCancel}>
          Cancel
        </button>
        <button className="close" onClick={onSave}>
          Save
        </button>
      </div>
    </div>
  );
}
