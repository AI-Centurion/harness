import { useState } from "react";
import { DictatedTextarea } from "../../dictation";
import { HelpTip } from "../../HelpTip";
import { HELP_LINKS } from "../../helpLinks";
import { MODELS, type Persona } from "../../util";
import { ConfirmRow } from "../window/ConfirmRow";
import { SettingsCard, SettingsCardBody } from "../window/SettingsCard";
import { SettingsField } from "../window/SettingsField";
import { NewerDefault } from "./NewerDefault";

// A persona's fields as text, to show a newer default next to the user's copy.
const personaText = (p: Persona) =>
  [`Description: ${p.description}`, `Model: ${p.model || "No model of its own"}`, `Tools: ${p.tools || "Every tool"}`, "", p.body].join("\n");

// The open persona's fields, its newer default if an update brought one, and Delete, Cancel and Save.
export function PersonaEditor(props: {
  draft: Persona;
  isNew: boolean;
  edit: (change: Partial<Persona>) => void;
  newer: Persona | undefined;
  onTakeNewer: (newer: Persona) => void;
  onKeepMine: () => void;
  onClose: () => void;
  onSave: () => void;
  onDelete: () => void;
}) {
  const { draft, isNew, edit, newer, onTakeNewer, onKeepMine, onClose, onSave, onDelete } = props;
  const [deleting, setDeleting] = useState(false);
  const harnessOwn = !!draft.role;
  return (
    <>
      <div className="settings-buttons settings-buttons-first">
        <button className="close" onClick={onClose}>
          All personas
        </button>
      </div>
      <SettingsCard
        icon={harnessOwn ? "robot" : "person"}
        tone="pr"
        title={draft.name || "New persona"}
        help={
          <HelpTip about="this persona" links={harnessOwn ? [] : [HELP_LINKS.tools]}>
            {harnessOwn ? (
              "One of Harness's own agents. You can change its instructions and model, but not its name or tools, and it cannot be deleted."
            ) : (
              <>
                <p>A name has lower-case letters, digits and hyphens.</p>
                <p>Tools are Claude Code tool names, separated by commas. Leave empty for every tool; a short list leaves more of the context free.</p>
              </>
            )}
          </HelpTip>
        }
        end={
          harnessOwn ? (
            <span className="settings-badge">Harness</span>
          ) : (
            !isNew && (
              <button className="close" disabled={deleting} onClick={() => setDeleting(true)}>
                Delete
              </button>
            )
          )
        }
      >
        {deleting && (
          <ConfirmRow question={`Delete the persona ${draft.name || "with no name"}?`} action="Delete" onYes={onDelete} onCancel={() => setDeleting(false)} />
        )}
        <SettingsCardBody>
          <SettingsField label="Name">
            <input autoComplete="off" spellCheck={false} readOnly={harnessOwn} value={draft.name} onChange={(e) => edit({ name: e.target.value })} />
          </SettingsField>
          <SettingsField label="Description">
            <input autoComplete="off" value={draft.description} onChange={(e) => edit({ description: e.target.value })} />
          </SettingsField>
          <SettingsField label="Model">
            <select value={draft.model} onChange={(e) => edit({ model: e.target.value })}>
              <option value="">{harnessOwn ? "Harness's default" : "No model of its own"}</option>
              {MODELS.map((m) => (
                <option key={m} value={m}>
                  {m}
                </option>
              ))}
            </select>
          </SettingsField>
          <SettingsField label="Tools">
            <input
              autoComplete="off"
              spellCheck={false}
              readOnly={harnessOwn}
              placeholder={harnessOwn ? "The Harness tools only" : "Every tool"}
              value={draft.tools}
              onChange={(e) => edit({ tools: e.target.value })}
            />
          </SettingsField>
          <div className="settings-field-text">
            <DictatedTextarea aria-label={`Instructions for ${draft.name}`} spellCheck={false} value={draft.body} onValue={(body) => edit({ body })} />
          </div>
          {newer && <NewerDefault text={personaText(newer)} useNew={() => onTakeNewer(newer)} keep={onKeepMine} />}
          <div className="settings-buttons">
            <button className="close" onClick={onClose}>
              Cancel
            </button>
            <button className="close" data-primary onClick={onSave}>
              Save
            </button>
          </div>
        </SettingsCardBody>
      </SettingsCard>
    </>
  );
}
