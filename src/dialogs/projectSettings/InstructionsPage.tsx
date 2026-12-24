import { useState } from "react";
import { DictatedTextarea } from "../../dictation";
import { HelpTip } from "../../HelpTip";
import { SettingsCard, SettingsCardBody } from "../../settings/window/SettingsCard";
import { invoke } from "../../transport";
import { baseName, type Project } from "../../util";
import { moveToClaudeMdPrompt } from "./moveToClaudeMdPrompt";
import { type Instructions } from "./useInstructions";

export function InstructionsPage({ project, instructions }: { project: Project; instructions: Instructions }) {
  return (
    <SettingsCard
      icon="document"
      tone="accent"
      title="Instructions"
      titleId="instructions-title"
      help={
        <HelpTip about="Instructions" id="instructions-help">
          <p>
            Given to every agent Harness starts in this project, after the app-wide rules. Agents that are already running keep the instructions
            they started with.
          </p>
          <p>Move to CLAUDE.md adds a queue item whose agent opens a pull request with this text, then clears it here.</p>
        </HelpTip>
      }
    >
      <SettingsCardBody>
        <DictatedTextarea
          className="settings-tall"
          aria-labelledby="instructions-title"
          aria-describedby="instructions-help"
          spellCheck={false}
          readOnly={instructions.text === null}
          value={instructions.text ?? ""}
          onValue={instructions.type}
        />
        <MoveToClaudeMd project={project} instructions={instructions} />
      </SettingsCardBody>
    </SettingsCard>
  );
}

// Asks a worker to move the instructions into the CLAUDE.md of one of the project's folders, and clears them here.
function MoveToClaudeMd({ project, instructions }: { project: Project; instructions: Instructions }) {
  const folders = project.project_contexts;
  const [chosen, setChosen] = useState<string | null>(null);
  const folder = folders.find((f) => f.path === chosen) ?? folders[0];
  const [moving, setMoving] = useState(false);
  const [moved, setMoved] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const text = instructions.text ?? "";

  async function move() {
    setMoving(true);
    setMoved(false);
    setError(null);
    try {
      await invoke("add_queue_item", { project: project.id, text: moveToClaudeMdPrompt(folder.path, text), images: [] });
      setMoved(true);
      if (!(await instructions.clear())) setError("Added to the queue, but the instructions saved here could not be cleared.");
    } catch (e) {
      setError(String(e));
    }
    setMoving(false);
  }

  return (
    <>
      <div className="settings-buttons">
        {folders.length > 1 && (
          <select aria-label="Folder whose CLAUDE.md gets the text" value={folder.path} onChange={(e) => setChosen(e.target.value)}>
            {folders.map((f) => (
              <option key={f.path} value={f.path}>
                {baseName(f.path)}
              </option>
            ))}
          </select>
        )}
        <button className="close" disabled={!folder || !text.trim() || moving} onClick={move}>
          {moving ? "Adding…" : "Move to CLAUDE.md"}
        </button>
      </div>
      {!folder && <p className="settings-note">Add a folder to this project to move the text.</p>}
      <p className="settings-note" role="status" hidden={!moved}>
        {moved && "Added to the queue. Its agent will open a pull request that adds this to CLAUDE.md."}
      </p>
      {error && <p className="error">{error}</p>}
    </>
  );
}
